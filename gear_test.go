package barcode

import (
	"bytes"
	"encoding/json"
	"encoding/xml"
	"image/color"
	"image/png"
	"io"
	"log/slog"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"reflect"
	"strings"
	"testing"

	gearkit "github.com/ZhijieGears/gearkit/go"
)

func testServer(t *testing.T) *httptest.Server {
	t.Helper()
	h, err := Handler(New())
	if err != nil {
		t.Fatal(err)
	}
	s := httptest.NewServer(gearkit.Mux(gearkit.Gear{Name: "barcode", Version: "test", Manifest: Manifest, Handler: h},
		false, slog.New(slog.NewJSONHandler(io.Discard, nil))))
	t.Cleanup(s.Close)
	return s
}

func paths(t *testing.T) map[string]string {
	t.Helper()
	b, err := os.ReadFile(filepath.Join("contract", "openapi.yaml"))
	if err != nil {
		t.Fatal(err)
	}
	out := map[string]string{}
	path := ""
	for _, line := range strings.Split(string(b), "\n") {
		if strings.HasPrefix(line, "  /") && strings.HasSuffix(line, ":") {
			path = strings.TrimSuffix(strings.TrimSpace(line), ":")
		} else if id, ok := strings.CutPrefix(strings.TrimSpace(line), "operationId: "); ok {
			out[id] = path
		}
	}
	return out
}

func params(c map[string]any) map[string]any {
	p := map[string]any{}
	if m, ok := c["params"].(map[string]any); ok {
		for k, v := range m {
			p[k] = v
		}
	}
	return p
}

func results(c map[string]any) map[string]any {
	r := map[string]any{}
	for k, v := range c {
		if k != "params" {
			r[k] = v
		}
	}
	return r
}

func post(t *testing.T, url string, body any) (int, string, []byte) {
	t.Helper()
	b, _ := json.Marshal(body)
	resp, err := http.Post(url, "application/json", bytes.NewReader(b))
	if err != nil {
		t.Fatal(err)
	}
	defer func() { _ = resp.Body.Close() }()
	out, _ := io.ReadAll(resp.Body)
	return resp.StatusCode, resp.Header.Get("Content-Type"), out
}

func TestManifestListsEveryOperation(t *testing.T) {
	if !strings.Contains(string(Manifest), "name: barcode\n") {
		t.Fatalf("manifest: %s", Manifest)
	}
	for op := range paths(t) {
		if !strings.Contains(string(Manifest), "  "+op+":") {
			t.Errorf("gear.yaml does not list %s", op)
		}
	}
}

func TestCasesOverHTTP(t *testing.T) {
	s := testServer(t)
	paths := paths(t)
	files, _ := filepath.Glob(filepath.Join("tests", "cases", "*.json"))
	if len(files) != len(paths) {
		t.Fatalf("%d case files for %d operations", len(files), len(paths))
	}
	for _, path := range files {
		raw, _ := os.ReadFile(path)
		var f struct {
			Operation string           `json:"operation"`
			Cases     []map[string]any `json:"cases"`
		}
		if err := json.Unmarshal(raw, &f); err != nil {
			t.Fatal(err)
		}
		batches := map[string][]map[string]any{}
		var order []string
		for _, c := range f.Cases {
			key, _ := json.Marshal(params(c))
			if _, ok := batches[string(key)]; !ok {
				order = append(order, string(key))
			}
			batches[string(key)] = append(batches[string(key)], c)
		}
		for _, key := range order {
			cases := batches[key]
			req := params(cases[0])
			values := []any{}
			for _, c := range cases {
				values = append(values, c["value"])
			}
			req["values"] = values
			code, _, body := post(t, s.URL+paths[f.Operation], req)
			if code != 200 {
				t.Fatalf("%s: status %d %s", f.Operation, code, body)
			}
			var got struct{ Results []map[string]any }
			if err := json.Unmarshal(body, &got); err != nil {
				t.Fatal(err)
			}
			for i, c := range cases {
				if want := results(c); !reflect.DeepEqual(got.Results[i], want) {
					t.Errorf("%s %q:\n got  %v\n want %v", f.Operation, c["value"], got.Results[i], want)
				}
			}
		}
	}
}

func TestRejectedRequests(t *testing.T) {
	s := testServer(t)
	cases := []struct {
		name, path string
		body       any
	}{
		{"no values", "/linear/encode", map[string]any{"symbology": "code128"}},
		{"no symbology", "/linear/encode", map[string]any{"values": []string{"A"}}},
		{"unknown symbology", "/linear/encode", map[string]any{"symbology": "code93", "values": []string{"A"}}},
		{"empty batch", "/linear/encode", map[string]any{"symbology": "code128", "values": []string{}}},
		{"too many", "/linear/encode", map[string]any{"symbology": "code128", "values": make([]string, 101)}},
		{"too long", "/linear/encode", map[string]any{"symbology": "code128", "values": []string{strings.Repeat("1", 257)}}},
		{"height zero", "/linear/encode", map[string]any{"symbology": "code128", "values": []string{"A"}, "height": 0}},
		{"module_px too large", "/linear/encode", map[string]any{"symbology": "code128", "values": []string{"A"}, "render": map[string]any{"module_px": 41}}},
		{"unknown format", "/linear/encode", map[string]any{"symbology": "code128", "values": []string{"A"}, "render": map[string]any{"formats": []string{"pdf"}}}},
		{"colour not hex", "/linear/encode", map[string]any{"symbology": "code128", "values": []string{"A"}, "render": map[string]any{"color": "black"}}},
		{"low contrast", "/linear/encode", map[string]any{"symbology": "code128", "values": []string{"A"}, "render": map[string]any{"color": "#D0D0D0"}}},
		{"light on dark", "/linear/encode", map[string]any{"symbology": "code128", "values": []string{"A"}, "render": map[string]any{"color": "#FFFFFF", "background": "#000000"}}},
		{"not json", "/linear/encode", "{"},
	}
	for _, c := range cases {
		code, ct, body := post(t, s.URL+c.path, c.body)
		var p map[string]any
		_ = json.Unmarshal(body, &p)
		if code != 400 || ct != "application/problem+json" || p["code"] != gearkit.CodeInvalidRequest || p["retryable"] != false {
			t.Errorf("%s: %d %s %s", c.name, code, ct, body)
		}
	}
	code, _, body := post(t, s.URL+"/nope", map[string]any{"values": []string{"x"}})
	if code != 404 || !strings.Contains(string(body), gearkit.CodeNotFound) {
		t.Errorf("unknown path: %d %s", code, body)
	}
}

type rendered struct {
	Modules   string `json:"modules"`
	QuietZone []int  `json:"quiet_zone"`
	SVG       string `json:"svg"`
	PNG       []byte `json:"png"`
}

func render(t *testing.T, s *httptest.Server, path string, req map[string]any) rendered {
	t.Helper()
	code, _, body := post(t, s.URL+path, req)
	var got struct{ Results []rendered }
	if err := json.Unmarshal(body, &got); code != 200 || err != nil || len(got.Results) != 1 {
		t.Fatalf("%d %s", code, body)
	}
	return got.Results[0]
}

func TestLinearImagesDrawTheModules(t *testing.T) {
	s := testServer(t)
	r := render(t, s, "/linear/encode", map[string]any{
		"symbology": "code128", "values": []string{"Gear 128"}, "height": 10, "human_readable": false,
		"render": map[string]any{"formats": []string{"svg", "png"}, "module_px": 3, "color": "#102030", "background": "#F0E0D0"},
	})
	img, err := png.Decode(bytes.NewReader(r.PNG))
	if err != nil {
		t.Fatal(err)
	}
	width := r.QuietZone[0] + len(r.Modules) + r.QuietZone[1]
	if b := img.Bounds(); b.Dx() != width*3 || b.Dy() != 30 {
		t.Fatalf("PNG is %v for %d by 10 modules at 3 px", b, width)
	}
	dark, light := color.RGBA{0x10, 0x20, 0x30, 255}, color.RGBA{0xF0, 0xE0, 0xD0, 255}
	for x := range width {
		want := light
		if m := x - r.QuietZone[0]; m >= 0 && m < len(r.Modules) && r.Modules[m] == '1' {
			want = dark
		}
		for _, y := range []int{0, 29} {
			if got := color.RGBAModel.Convert(img.At(x*3+1, y)); got != want {
				t.Fatalf("pixel of module %d row %d is %v, want %v", x, y, got, want)
			}
		}
	}
	var svg struct {
		Width   string `xml:"width,attr"`
		Height  string `xml:"height,attr"`
		ViewBox string `xml:"viewBox,attr"`
	}
	if err := xml.Unmarshal([]byte(r.SVG), &svg); err != nil {
		t.Fatal(err)
	}
	if svg.Width != itoa(width*3) || svg.Height != "30" || svg.ViewBox != "0 0 "+itoa(width)+" 10" {
		t.Errorf("SVG size %s x %s, viewBox %s", svg.Width, svg.Height, svg.ViewBox)
	}
	if !strings.Contains(r.SVG, `fill="#102030"`) || !strings.Contains(r.SVG, `fill="#F0E0D0"`) {
		t.Errorf("SVG colours: %s", r.SVG[:200])
	}
}

func TestHumanReadableTextIsDrawnBelowTheBars(t *testing.T) {
	s := testServer(t)
	for _, sym := range []string{"code128", "ean-13"} {
		req := func(hrt bool) rendered {
			return render(t, s, "/linear/encode", map[string]any{
				"symbology": sym, "values": []string{"590123412345"}, "height": 40, "human_readable": hrt,
				"render": map[string]any{"formats": []string{"png"}, "module_px": 2},
			})
		}
		with, without := req(true), req(false)
		a, _ := png.Decode(bytes.NewReader(with.PNG))
		b, _ := png.Decode(bytes.NewReader(without.PNG))
		if a.Bounds().Dx() != b.Bounds().Dx() || a.Bounds().Dy() <= b.Bounds().Dy()+10 {
			t.Errorf("%s: with text %v, without %v", sym, a.Bounds(), b.Bounds())
		}
		inked := 0
		for y := 82; y < a.Bounds().Dy(); y++ {
			for x := range a.Bounds().Dx() {
				if r, _, _, _ := a.At(x, y).RGBA(); r < 0x8000 {
					inked++
				}
			}
		}
		if inked < 100 {
			t.Errorf("%s: %d dark pixels below the bars", sym, inked)
		}
	}
}

func itoa(n int) string {
	b, _ := json.Marshal(n)
	return string(b)
}

