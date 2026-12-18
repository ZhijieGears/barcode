package barcode

import (
	"bytes"
	"encoding/base64"
	"encoding/json"
	"image"
	"image/png"
	"io"
	"math/rand/v2"
	"net/http"
	"strings"
	"testing"
	"time"

	gearkit "github.com/ZhijieGears/gearkit/go"
)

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
	code, _, body := call(t, url+"/read", req)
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
	for name, c := range gearkit.LoadModes() {
		s := serverWith(t, t.TempDir(), c)
		code, _, body := call(t, s.URL+"/read", map[string]any{"values": []string{"AAAA"}})
		if code != 503 || !strings.Contains(string(body), gearkit.CodeDataMissing) {
			t.Errorf("%s: read %d %s", name, code, body)
		}
		if code, _, body := call(t, s.URL+"/matrix/encode", map[string]any{"symbology": "qr", "values": []string{"A"}}); code != 200 {
			t.Errorf("%s: encode without the reader %d %s", name, code, body)
		}
	}
}

// TestReadPastTheTimeBudgetIsATimeout: a read that outlasts Gear-Timeout answers 504 gear.timeout at the deadline,
// not a result or a problem of the image, and the next read works. Random pixels make zxing.wasm search every
// reader for about 0.3 s (1000 by 1000).
func TestReadPastTheTimeBudgetIsATimeout(t *testing.T) {
	s := testServer(t)
	img := image.NewGray(image.Rect(0, 0, 1000, 1000))
	rng := rand.New(rand.NewPCG(1, 2))
	for i := range img.Pix {
		img.Pix[i] = byte(rng.Uint32())
	}
	var buf bytes.Buffer
	if err := png.Encode(&buf, img); err != nil {
		t.Fatal(err)
	}
	body, _ := json.Marshal(map[string]any{"values": []string{base64.StdEncoding.EncodeToString(buf.Bytes())}})
	req, err := http.NewRequest(http.MethodPost, s.URL+"/read", bytes.NewReader(body))
	if err != nil {
		t.Fatal(err)
	}
	req.Header.Set("Content-Type", "application/json")
	req.Header.Set(gearkit.TimeoutHeader, "100")
	start := time.Now()
	resp, err := http.DefaultClient.Do(req)
	if err != nil {
		t.Fatal(err)
	}
	defer func() { _ = resp.Body.Close() }()
	got, _ := io.ReadAll(resp.Body)
	took := time.Since(start)
	if resp.StatusCode != http.StatusGatewayTimeout || !strings.Contains(string(got), gearkit.CodeTimeout) {
		t.Errorf("read past a budget of 100 ms: %d %s", resp.StatusCode, got)
	}
	if took > time.Second {
		t.Errorf("the timeout came after %v under a budget of 100 ms", took)
	}
	qr := renderMatrix(t, s, map[string]any{
		"symbology": "qr", "values": []string{"Gear budget"}, "render": map[string]any{"formats": []string{"png"}},
	})
	found := readImages(t, s.URL, map[string]any{"values": []string{base64.StdEncoding.EncodeToString(qr.PNG)}})[0]
	if len(found) != 1 || found[0].Text != "Gear budget" {
		t.Errorf("read after a timeout: %v", found)
	}
}
