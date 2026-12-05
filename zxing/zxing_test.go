package zxing_test

import (
	"context"
	"encoding/base64"
	"os"
	"path/filepath"
	"sync"
	"testing"

	"github.com/ZhijieGears/gearkit/go/datapack"

	"github.com/ZhijieGears/barcode"
	"github.com/ZhijieGears/barcode/gen"
	"github.com/ZhijieGears/barcode/ops"
	"github.com/ZhijieGears/barcode/zxing"
)

func TestConcurrentReadsShareTheInstances(t *testing.T) {
	dir := t.TempDir()
	if err := datapack.Install(dir, barcode.Manifest); err != nil {
		t.Fatal(err)
	}
	wasm, err := os.ReadFile(filepath.Join(dir, "zxing.wasm"))
	if err != nil {
		t.Fatal(err)
	}
	r, err := zxing.New(wasm, 2)
	if err != nil {
		t.Fatal(err)
	}
	m, p := ops.EncodeMatrix("Gear concurrency", ops.MatrixOptions{Symbology: "qr", ECC: "M", Mask: -1, ECI: -1})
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
	var wg sync.WaitGroup
	for range 8 {
		wg.Go(func() {
			for range 5 {
				got, err := r.Read(context.Background(), img.Pix, img.Rect.Dx(), img.Rect.Dy(), "QRCode")
				if err != nil || len(got) != 1 || got[0].Text != "Gear concurrency" {
					t.Errorf("read %v %v", got, err)
				}
			}
		})
	}
	wg.Wait()
	if _, err := r.Read(context.Background(), img.Pix[1:], img.Rect.Dx(), img.Rect.Dy(), ""); err == nil {
		t.Error("a short image was read")
	}
}
