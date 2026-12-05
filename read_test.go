package barcode

import (
	"encoding/base64"
	"encoding/json"
	"fmt"
	"os"
	"strings"
	"testing"

	gearkit "github.com/ZhijieGears/gearkit/go"
	"github.com/ZhijieGears/gearkit/go/datapack"
)

var dataDir string

func TestMain(m *testing.M) {
	dir, err := os.MkdirTemp("", "barcode-data")
	if err == nil {
		err = datapack.Install(dir, Manifest)
	}
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	dataDir = dir
	code := m.Run()
	_ = os.RemoveAll(dir)
	os.Exit(code)
}

type readSymbol struct {
	Symbology string `json:"symbology"`
	Text      string `json:"text"`
	Position  []struct {
		X int `json:"x"`
		Y int `json:"y"`
	} `json:"position"`
}

func readImages(t *testing.T, url string, req map[string]any) [][]readSymbol {
	t.Helper()
	code, _, body := post(t, url+"/read", req)
	var got struct {
		Results []struct {
			Symbols []readSymbol `json:"symbols"`
		}
	}
	if err := json.Unmarshal(body, &got); code != 200 || err != nil {
		t.Fatalf("%d %s", code, body)
	}
	out := make([][]readSymbol, len(got.Results))
	for i, r := range got.Results {
		out[i] = r.Symbols
	}
	return out
}

func TestReadPositions(t *testing.T) {
	s := testServer(t)
	for _, sym := range []string{"qr", "datamatrix", "aztec", "pdf417"} {
		r := renderMatrix(t, s, map[string]any{
			"symbology": sym, "values": []string{"Gear position"}, "render": map[string]any{"formats": []string{"png"}, "module_px": 4},
		})
		found := readImages(t, s.URL, map[string]any{"values": []string{base64.StdEncoding.EncodeToString(r.PNG)}})[0]
		if len(found) != 1 {
			t.Fatalf("%s: %d symbols", sym, len(found))
		}
		q, w, h := r.QuietZone*4, len(r.Modules[0])*4, len(r.Modules)*4
		want := [4][2]int{{q, q}, {q + w - 1, q}, {q + w - 1, q + h - 1}, {q, q + h - 1}}
		for i, p := range found[0].Position {
			if abs(p.X-want[i][0]) > 4 || abs(p.Y-want[i][1]) > 4 {
				t.Errorf("%s: corner %d at %d,%d, the symbol's at %v", sym, i, p.X, p.Y, want[i])
			}
		}
	}
	lin := render(t, s, "/linear/encode", map[string]any{
		"symbology": "code128", "values": []string{"Gear 128"}, "height": 20, "human_readable": false,
		"render": map[string]any{"formats": []string{"png"}, "module_px": 3},
	})
	found := readImages(t, s.URL, map[string]any{"values": []string{base64.StdEncoding.EncodeToString(lin.PNG)}})[0]
	if len(found) != 1 {
		t.Fatalf("code128: %d symbols", len(found))
	}
	x0, x1 := lin.QuietZone[0]*3, (lin.QuietZone[0]+len(lin.Modules))*3-1
	for i, p := range found[0].Position {
		x := []int{x0, x1, x1, x0}[i]
		if abs(p.X-x) > 3 || p.Y < 0 || p.Y >= 60 {
			t.Errorf("code128: corner %d at %d,%d, the bars span x %d to %d", i, p.X, p.Y, x0, x1)
		}
	}
}

func abs(n int) int { return max(n, -n) }

func TestReadWithoutTheDataPackage(t *testing.T) {
	for _, m := range loadModes {
		g, err := New(m.c, t.TempDir())
		if err != nil {
			t.Fatalf("%s: %v", m.name, err)
		}
		h, err := Handler(g)
		if err != nil {
			t.Fatal(err)
		}
		s := serve(t, h)
		code, _, body := post(t, s.URL+"/read", map[string]any{"values": []string{"AAAA"}})
		if code != 503 || !strings.Contains(string(body), gearkit.CodeDataMissing) {
			t.Errorf("%s: read %d %s", m.name, code, body)
		}
		if code, _, body := post(t, s.URL+"/matrix/encode", map[string]any{"symbology": "qr", "values": []string{"A"}}); code != 200 {
			t.Errorf("%s: encode without the reader %d %s", m.name, code, body)
		}
	}
}

func TestRejectedReadRequests(t *testing.T) {
	s := testServer(t)
	for name, body := range map[string]any{
		"no values":          map[string]any{},
		"empty batch":        map[string]any{"values": []string{}},
		"too many":           map[string]any{"values": make([]string, 11)},
		"unknown symbology":  map[string]any{"values": []string{"AAAA"}, "symbologies": []string{"hanxin"}},
		"repeated symbology": map[string]any{"values": []string{"AAAA"}, "symbologies": []string{"qr", "qr"}},
	} {
		code, _, out := post(t, s.URL+"/read", body)
		if code != 400 || !strings.Contains(string(out), gearkit.CodeInvalidRequest) {
			t.Errorf("%s: %d %s", name, code, out)
		}
	}
}
