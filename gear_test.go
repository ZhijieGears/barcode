package barcode

import (
	"bytes"
	"encoding/base64"
	"encoding/json"
	"encoding/xml"
	"fmt"
	"image"
	"image/color"
	"image/png"
	"io"
	"log/slog"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"reflect"
	"slices"
	"strings"
	"testing"

	gearkit "github.com/ZhijieGears/gearkit/go"
	"github.com/ZhijieGears/gearkit/go/datapack"
)

func testServer(t *testing.T) *httptest.Server {
	t.Helper()
	return serverWith(t, dataDir(t), loadModes[0].c)
}

func dataDir(t *testing.T) string {
	t.Helper()
	dir := t.TempDir()
	if err := datapack.Install(dir, Manifest); err != nil {
		t.Fatal(err)
	}
	return dir
}

var loadModes = []struct {
	name string
	c    gearkit.Config
}{{"lazy", gearkit.LoadModes()["lazy"]}, {"eager", gearkit.LoadModes()["eager"]}}

func serverWith(t *testing.T, dir string, c gearkit.Config) *httptest.Server {
	t.Helper()
	h, err := Open(dir, c)
	if err != nil {
		t.Fatal(err)
	}
	return serve(t, h)
}

func serve(t *testing.T, h http.Handler) *httptest.Server {
	t.Helper()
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

func results(c map[string]any, got map[string]any) map[string]any {
	r := map[string]any{}
	for k, v := range c {
		if _, echoed := got["value"]; k != "params" && k != "note" && (k != "value" || echoed) {
			r[k] = v
		}
	}
	return r
}

func drop(v any, keys []string) any {
	switch v := v.(type) {
	case map[string]any:
		out := map[string]any{}
		for k, e := range v {
			if !slices.Contains(keys, k) {
				out[k] = drop(e, keys)
			}
		}
		return out
	case []any:
		out := make([]any, len(v))
		for i, e := range v {
			out[i] = drop(e, keys)
		}
		return out
	}
	return v
}

func caseName(c map[string]any) string {
	if n, ok := c["note"].(string); ok {
		return n
	}
	return fmt.Sprintf("%q", c["value"])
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
	dir := dataDir(t)
	for _, m := range loadModes {
		t.Run(m.name, func(t *testing.T) { casesOverHTTP(t, serverWith(t, dir, m.c)) })
	}
}

func casesOverHTTP(t *testing.T, s *httptest.Server) {
	paths := paths(t)
	files, _ := filepath.Glob(filepath.Join("tests", "cases", "*.json"))
	if len(files) != len(paths) {
		t.Fatalf("%d case files for %d operations", len(files), len(paths))
	}
	for _, path := range files {
		raw, _ := os.ReadFile(path)
		var f struct {
			Operation string           `json:"operation"`
			Unchecked []string         `json:"unchecked"`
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
		for _, key := range slices.Clone(order) {
			for cs := batches[key]; len(cs) > 10; cs = cs[10:] {
				batches[key] = cs[:10]
				key += " "
				order = append(order, key)
				batches[key] = cs[10:]
			}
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
				res, _ := drop(got.Results[i], f.Unchecked).(map[string]any)
				if want := results(c, res); !reflect.DeepEqual(res, want) {
					t.Errorf("%s %s:\n got  %v\n want %v", f.Operation, caseName(c), res, want)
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
		{"matrix too long", "/matrix/encode", map[string]any{"symbology": "qr", "values": []string{strings.Repeat("1", 8001)}}},
		{"qr ecc", "/matrix/encode", map[string]any{"symbology": "qr", "values": []string{"A"}, "ecc": "X"}},
		{"datamatrix ecc", "/matrix/encode", map[string]any{"symbology": "datamatrix", "values": []string{"A"}, "ecc": "M"}},
		{"hanxin ecc", "/matrix/encode", map[string]any{"symbology": "hanxin", "values": []string{"A"}, "ecc": "L5"}},
		{"pdf417 ecc", "/matrix/encode", map[string]any{"symbology": "pdf417", "values": []string{"A"}, "ecc": "9"}},
		{"aztec ecc", "/matrix/encode", map[string]any{"symbology": "aztec", "values": []string{"A"}, "ecc": "96"}},
		{"qr size", "/matrix/encode", map[string]any{"symbology": "qr", "values": []string{"A"}, "size": "41"}},
		{"datamatrix size", "/matrix/encode", map[string]any{"symbology": "datamatrix", "values": []string{"A"}, "size": "11x11"}},
		{"aztec size", "/matrix/encode", map[string]any{"symbology": "aztec", "values": []string{"A"}, "size": "c5"}},
		{"pdf417 size", "/matrix/encode", map[string]any{"symbology": "pdf417", "values": []string{"A"}, "size": "3"}},
		{"hanxin mask", "/matrix/encode", map[string]any{"symbology": "hanxin", "values": []string{"A"}, "mask": 4}},
		{"datamatrix mask", "/matrix/encode", map[string]any{"symbology": "datamatrix", "values": []string{"A"}, "mask": 1}},
		{"qr columns", "/matrix/encode", map[string]any{"symbology": "qr", "values": []string{"A"}, "columns": 3}},
		{"qr shape", "/matrix/encode", map[string]any{"symbology": "qr", "values": []string{"A"}, "shape": "rectangle"}},
		{"gs1 with eci", "/matrix/encode", map[string]any{"symbology": "gs1-qr", "values": []string{"(01)09520123456788"}, "eci": 26}},
		{"gs1 hex", "/matrix/encode", map[string]any{"symbology": "gs1-datamatrix", "values": []string{"00"}, "input": "hex"}},
		{"eci without character set", "/matrix/encode", map[string]any{"symbology": "qr", "values": []string{"A"}, "eci": 13}},
		{"logo on aztec", "/matrix/encode", map[string]any{"symbology": "aztec", "values": []string{"A"}, "logo": map[string]any{"image": logoPNG(t)}}},
		{"logo not base64", "/matrix/encode", map[string]any{"symbology": "qr", "values": []string{"A"}, "logo": map[string]any{"image": "!!"}}},
		{"logo not an image", "/matrix/encode", map[string]any{"symbology": "qr", "values": []string{"A"}, "logo": map[string]any{"image": "AAAA"}}},
		{"logo size", "/matrix/encode", map[string]any{"symbology": "qr", "values": []string{"A"}, "logo": map[string]any{"image": logoPNG(t), "size": 41}}},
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

func logoPNG(t *testing.T) string {
	t.Helper()
	img := image.NewRGBA(image.Rect(0, 0, 20, 10))
	for i := range img.Pix {
		img.Pix[i] = []byte{0xC0, 0x20, 0x20, 0xFF}[i%4]
	}
	var b bytes.Buffer
	if err := png.Encode(&b, img); err != nil {
		t.Fatal(err)
	}
	return base64.StdEncoding.EncodeToString(b.Bytes())
}

type matrixRendered struct {
	Valid     bool     `json:"valid"`
	Problems  []string `json:"problems"`
	Modules   []string `json:"modules"`
	QuietZone int      `json:"quiet_zone"`
	SVG       string   `json:"svg"`
	PNG       []byte   `json:"png"`
}

func renderMatrix(t *testing.T, s *httptest.Server, req map[string]any) matrixRendered {
	t.Helper()
	code, _, body := post(t, s.URL+"/matrix/encode", req)
	var got struct{ Results []matrixRendered }
	if err := json.Unmarshal(body, &got); code != 200 || err != nil || len(got.Results) != 1 {
		t.Fatalf("%d %s", code, body)
	}
	return got.Results[0]
}

func TestMatrixImagesDrawTheModules(t *testing.T) {
	s := testServer(t)
	for _, sym := range []string{"qr", "pdf417", "aztec"} {
		r := renderMatrix(t, s, map[string]any{
			"symbology": sym, "values": []string{"Gear matrix"},
			"render": map[string]any{"formats": []string{"svg", "png"}, "module_px": 2, "color": "#203040"},
		})
		img, err := png.Decode(bytes.NewReader(r.PNG))
		if err != nil {
			t.Fatal(err)
		}
		q := r.QuietZone
		w, h := len(r.Modules[0])+2*q, len(r.Modules)+2*q
		if b := img.Bounds(); b.Dx() != w*2 || b.Dy() != h*2 {
			t.Fatalf("%s: PNG is %v for %d by %d modules at 2 px", sym, b, w, h)
		}
		dark, light := color.RGBA{0x20, 0x30, 0x40, 255}, color.RGBA{0xFF, 0xFF, 0xFF, 255}
		for y := range h {
			for x := range w {
				want := light
				if y >= q && y < h-q && x >= q && x < w-q && r.Modules[y-q][x-q] == '1' {
					want = dark
				}
				if got := color.RGBAModel.Convert(img.At(x*2+1, y*2+1)); got != want {
					t.Fatalf("%s: pixel of module %d,%d is %v, want %v", sym, x, y, got, want)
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
		if svg.Width != itoa(w*2) || svg.Height != itoa(h*2) || svg.ViewBox != "0 0 "+itoa(w)+" "+itoa(h) {
			t.Errorf("%s: SVG size %s x %s, viewBox %s", sym, svg.Width, svg.Height, svg.ViewBox)
		}
	}
}

func TestLogoIsDrawnOverTheCentreWithinTheErrorBudget(t *testing.T) {
	s := testServer(t)
	value := "https://example.com/products/12345?ref=logo"
	req := func(size int) map[string]any {
		return map[string]any{
			"symbology": "qr", "values": []string{value}, "ecc": "H",
			"logo":   map[string]any{"image": logoPNG(t), "size": size},
			"render": map[string]any{"formats": []string{"svg", "png"}, "module_px": 4},
		}
	}
	plain := renderMatrix(t, s, map[string]any{"symbology": "qr", "values": []string{value}, "ecc": "H"})
	r := renderMatrix(t, s, req(15))
	if !r.Valid || !reflect.DeepEqual(r.Modules, plain.Modules) {
		t.Fatalf("with logo: valid %v, modules changed %v", r.Valid, !reflect.DeepEqual(r.Modules, plain.Modules))
	}
	img, err := png.Decode(bytes.NewReader(r.PNG))
	if err != nil {
		t.Fatal(err)
	}
	c := img.Bounds().Dx() / 2
	if red, g, _, _ := img.At(c, c).RGBA(); red < 0xB000 || g > 0x3000 {
		t.Errorf("centre pixel %v is not the logo", img.At(c, c))
	}
	if !strings.Contains(r.SVG, "<image ") || !strings.Contains(r.SVG, "data:image/png;base64,") {
		t.Errorf("SVG has no logo image")
	}
	if big := renderMatrix(t, s, req(40)); big.Valid || !reflect.DeepEqual(big.Problems, []string{"logo"}) {
		t.Errorf("a 40%% logo: valid %v problems %v", big.Valid, big.Problems)
	}
}
