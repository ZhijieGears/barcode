package zxing_test

import (
	"context"
	"encoding/base64"
	"errors"
	"go/parser"
	"go/token"
	"io/fs"
	"math/rand/v2"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"sync"
	"testing"
	"time"

	"github.com/ZhijieGears/gearkit/go/datapack"

	"github.com/ZhijieGears/barcode"
	"github.com/ZhijieGears/barcode/gen"
	"github.com/ZhijieGears/barcode/ops"
	"github.com/ZhijieGears/barcode/zxing"
)

func reader(t *testing.T, instances int) *zxing.Reader {
	t.Helper()
	dir := t.TempDir()
	if err := datapack.Install(dir, barcode.Manifest); err != nil {
		t.Fatal(err)
	}
	wasm, err := os.ReadFile(filepath.Join(dir, "zxing.wasm"))
	if err != nil {
		t.Fatal(err)
	}
	r, err := zxing.New(wasm, instances)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { _ = r.Close(context.Background()) })
	return r
}

type grey struct {
	pix           []byte
	width, height int
}

func qr(t *testing.T, text string) grey {
	t.Helper()
	m, p := ops.EncodeMatrix(text, ops.MatrixOptions{Symbology: "qr", ECC: "M", Mask: -1, ECI: -1})
	if p != "" {
		t.Fatal(p)
	}
	style, _, err := ops.StyleOf(gen.OptRender{})
	if err != nil {
		t.Fatal(err)
	}
	img, p := ops.Grey(base64.StdEncoding.EncodeToString(ops.MatrixCanvas(m, nil).PNG(style)))
	if p != "" {
		t.Fatal(p)
	}
	return grey{img.Pix, img.Rect.Dx(), img.Rect.Dy()}
}

func TestConcurrentReadsShareTheInstances(t *testing.T) {
	r := reader(t, 2)
	img := qr(t, "Gear concurrency")
	var wg sync.WaitGroup
	for range 8 {
		wg.Go(func() {
			for range 5 {
				got, err := r.Read(context.Background(), img.pix, img.width, img.height, "QRCode")
				if err != nil || len(got) != 1 || got[0].Text != "Gear concurrency" {
					t.Errorf("read %v %v", got, err)
				}
			}
		})
	}
	wg.Wait()
	if _, err := r.Read(context.Background(), img.pix[1:], img.width, img.height, ""); err == nil {
		t.Error("a short image was read")
	}
}

// noise is an image of random pixels in which zxing.wasm finds nothing; with every reader on, 1000 by 1000 pixels
// take about 0.3 s (measured on the development machine, wazero v1.12.0).
func noise(side int) grey {
	rng := rand.New(rand.NewPCG(1, 2))
	pix := make([]byte, side*side)
	for i := range pix {
		pix[i] = byte(rng.Uint32())
	}
	return grey{pix, side, side}
}

// TestDeadlineEndsAReadAtOnce: a read whose deadline passes returns context.DeadlineExceeded without waiting for
// zx_read, which finishes in the background on its instance; the next read gets that slot back and works (README of
// gearkit/go v0.9.0, section WebAssembly).
func TestDeadlineEndsAReadAtOnce(t *testing.T) {
	r := reader(t, 1)
	img := qr(t, "Gear deadline")
	read := func(ctx context.Context, g grey) ([]zxing.Symbol, error) {
		return r.Read(ctx, g.pix, g.width, g.height, "")
	}
	if got, err := read(context.Background(), img); err != nil || len(got) != 1 {
		t.Fatalf("read %v %v", got, err)
	}
	expired, cancel := context.WithDeadline(context.Background(), time.Now().Add(-time.Second))
	defer cancel()
	if got, err := read(expired, img); !errors.Is(err, context.DeadlineExceeded) || got != nil {
		t.Errorf("read past the deadline: %v %v, want no symbols and context.DeadlineExceeded", got, err)
	}
	if got, err := read(context.Background(), img); err != nil || len(got) != 1 || got[0].Text != "Gear deadline" {
		t.Fatalf("read after an expired deadline: %v %v", got, err)
	}
	long := noise(1000)
	start := time.Now()
	if _, err := read(context.Background(), long); err != nil {
		t.Fatal(err)
	}
	whole := time.Since(start)
	t.Logf("a whole read of the noise took %v", whole)
	ctx, cancel := context.WithTimeout(context.Background(), whole/20)
	defer cancel()
	start = time.Now()
	got, err := read(ctx, long)
	if !errors.Is(err, context.DeadlineExceeded) || got != nil {
		t.Fatalf("read of %v under a deadline of %v: %v %v, want no symbols and context.DeadlineExceeded", whole, whole/20, got, err)
	}
	if took := time.Since(start); took > whole/2 {
		t.Errorf("the read returned after %v under a deadline of %v; a whole read takes %v", took, whole/20, whole)
	}
	if got, err := read(context.Background(), img); err != nil || len(got) != 1 || got[0].Text != "Gear deadline" {
		t.Errorf("read after an abandoned read: %v %v", got, err)
	}
}

// TestRuntimeComesFromGearkit keeps the Gear's WebAssembly on gearkit's pool, which holds the process's compilation
// cache and answers calls at their deadline (README of gearkit/go v0.9.0, section WebAssembly).
func TestRuntimeComesFromGearkit(t *testing.T) {
	root := ".."
	err := filepath.WalkDir(root, func(path string, d fs.DirEntry, err error) error {
		if err != nil {
			return err
		}
		if d.IsDir() && path != root {
			if _, err := os.Stat(filepath.Join(path, "go.mod")); err == nil {
				return filepath.SkipDir
			}
		}
		if d.IsDir() || !strings.HasSuffix(path, ".go") {
			return nil
		}
		f, err := parser.ParseFile(token.NewFileSet(), path, nil, parser.ImportsOnly)
		if err != nil {
			return err
		}
		for _, imp := range f.Imports {
			p, _ := strconv.Unquote(imp.Path.Value)
			if p == "github.com/tetratelabs/wazero" || strings.HasPrefix(p, "github.com/tetratelabs/wazero/imports") {
				t.Errorf("%s imports %s: run WebAssembly through github.com/ZhijieGears/gearkit/go/wasmpool", path, p)
			}
		}
		return nil
	})
	if err != nil {
		t.Fatal(err)
	}
}
