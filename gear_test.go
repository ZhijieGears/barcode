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
	"io/fs"
	"log/slog"
	"maps"
	"math"
	"net/http"
	"net/http/httptest"
	"os"
	"os/exec"
	"path/filepath"
	"reflect"
	"slices"
	"strings"
	"sync"
	"testing"

	gearkit "github.com/ZhijieGears/gearkit/go"
	"github.com/ZhijieGears/gearkit/go/datapack"
	"go.yaml.in/yaml/v4"

	"github.com/ZhijieGears/barcode/internal/casejson"
)

func dataDir(t *testing.T) string {
	t.Helper()
	dir := t.TempDir()
	if err := datapack.Install(dir, Manifest); err != nil {
		t.Fatal(err)
	}
	return dir
}

func serverWith(t *testing.T, dir string, c gearkit.Config) *httptest.Server {
	t.Helper()
	h, err := Open(dir, c)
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

var batch = map[string]struct {
	field string
	item  []string
}{
	"encodeLinear": {"values", []string{"value"}},
	"encodeMatrix": {"values", []string{"value"}},
	"read":         {"values", []string{"value"}},
}

func item(c map[string]any, keys []string) any {
	if len(keys) == 1 && !strings.Contains(keys[0], ":") {
		return c[keys[0]]
	}
	m := map[string]any{}
	for _, k := range keys {
		from, to, ok := strings.Cut(k, ":")
		if !ok {
			to = from
		}
		m[to] = c[from]
	}
	return m
}

func TestItemTakesTheBatchFields(t *testing.T) {
	c := map[string]any{"a": 1.0, "a_text": "x", "b": true, "params": map[string]any{}}
	for _, k := range []struct {
		keys []string
		want any
	}{
		{[]string{"a"}, 1.0},
		{[]string{"a_text:a"}, map[string]any{"a": "x"}},
		{[]string{"a_text:a", "b"}, map[string]any{"a": "x", "b": true}},
	} {
		if got := item(c, k.keys); !reflect.DeepEqual(got, k.want) {
			t.Errorf("item(%v) = %v, want %v", k.keys, got, k.want)
		}
	}
}

func TestCaseFilesKeepNumberText(t *testing.T) {
	path := filepath.Join(t.TempDir(), "op.json")
	if err := os.WriteFile(path, []byte(`{"operation": "op", "cases": [{"a": 1.10, "b": "1.10"}]}`), 0o600); err != nil {
		t.Fatal(err)
	}
	f := readCases(t, path)
	if want := []map[string]any{{"a": json.Number("1.10"), "b": "1.10"}}; f.Operation != "op" || !reflect.DeepEqual(f.Cases, want) {
		t.Errorf("got %#v", f)
	}
}

type caseFile struct {
	Operation string           `json:"operation"`
	Echo      []string         `json:"echo"`
	Cases     []map[string]any `json:"cases"`
}

func readCases(t *testing.T, path string) caseFile {
	t.Helper()
	raw, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	var f caseFile
	if err := casejson.Decode(raw, &f); err != nil {
		t.Fatalf("%s: %v", path, err)
	}
	return f
}

func testServer(t *testing.T) *httptest.Server {
	t.Helper()
	return serverWith(t, dataDir(t), gearkit.Config{})
}

func call(t *testing.T, url string, body any) (int, string, []byte) {
	t.Helper()
	code, ct, b, err := post(url, body)
	if err != nil {
		t.Fatal(err)
	}
	return code, ct, b
}

func post(url string, body any) (int, string, []byte, error) {
	b, _ := json.Marshal(body)
	resp, err := http.Post(url, "application/json", bytes.NewReader(b))
	if err != nil {
		return 0, "", nil, err
	}
	defer func() { _ = resp.Body.Close() }()
	out, err := io.ReadAll(resp.Body)
	return resp.StatusCode, resp.Header.Get("Content-Type"), out, err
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

func TestServes(t *testing.T) {
	dir := dataDir(t)
	if len(paths(t)) == 0 {
		if _, err := Open(dir, gearkit.Config{}); err == nil {
			t.Fatal("the Gear starts without any operation in its contract")
		}
		return
	}
	s := serverWith(t, dir, gearkit.Config{})
	resp, err := http.Get(s.URL + "/manifest")
	if err != nil {
		t.Fatal(err)
	}
	defer func() { _ = resp.Body.Close() }()
	if b, _ := io.ReadAll(resp.Body); !bytes.Equal(b, Manifest) {
		t.Errorf("manifest: %s", b)
	}
	code, _, body, err := post(s.URL+"/nope", map[string]any{})
	if err != nil || code != http.StatusNotFound || !strings.Contains(string(body), gearkit.CodeNotFound) {
		t.Errorf("unknown path: %d %s %v", code, body, err)
	}
}

func caseFiles(t *testing.T) (map[string]string, []string) {
	t.Helper()
	paths := paths(t)
	files, _ := filepath.Glob(filepath.Join("tests", "cases", "*.json"))
	if len(files) != len(paths) {
		t.Fatalf("%d case files for %d operations", len(files), len(paths))
	}
	return paths, files
}

// Every case runs with every unit loaded at start-up, the default (launchpad docs/platform/performance.md section 2).
func TestCasesOverHTTP(t *testing.T) {
	paths, files := caseFiles(t)
	if len(files) == 0 {
		return
	}
	s := serverWith(t, dataDir(t), gearkit.Config{})
	for _, path := range files {
		for _, p := range caseProblems(s, paths, readCases(t, path), limits(t, paths)) {
			t.Error(p)
		}
	}
}

// unitCase names, for every load unit New registers, one case that uses it: the file in tests/cases and the case's
// note (launchpad docs/platform/performance.md section 2: one case per unit).
var unitCase = map[string]struct{ file, note string }{
	"qr":         {"encode-matrix.json", "qr version 1-M, numeric"},
	"datamatrix": {"encode-matrix.json", "datamatrix 10x10, digit pairs"},
	"aztec":      {"encode-matrix.json", "aztec compact 1"},
	"hanxin":     {"encode-matrix.json", "hanxin version 1, numeric"},
	"font":       {"encode-linear.json", "code128 drawn as SVG with its human readable text"},
	"zxing":      {"read.json", "qr drawn at 3 pixels a module"},
}

// In the lazy mode each unit loads on its first use, and several requests using it first at once are safe
// (launchpad docs/platform/performance.md section 2); gearcheck -race runs this under the race detector in CI.
func TestLazyUnitsLoadOnFirstUse(t *testing.T) {
	paths, _ := caseFiles(t)
	dir := dataDir(t)
	lazy := gearkit.LoadModes()["lazy"]
	_, units, err := New(dir, lazy)
	if len(paths) == 0 {
		return
	}
	if err != nil {
		t.Fatal(err)
	}
	for _, u := range units.Names() {
		if _, ok := unitCase[u]; !ok {
			t.Errorf("load unit %s has no case in unitCase", u)
		}
	}
	for u, c := range unitCase {
		if !slices.Contains(units.Names(), u) {
			t.Errorf("unitCase names %s, which is not a load unit", u)
			continue
		}
		f := readCases(t, filepath.Join("tests", "cases", c.file))
		f.Cases = slices.DeleteFunc(f.Cases, func(k map[string]any) bool { return k["note"] != c.note })
		if len(f.Cases) == 0 {
			t.Errorf("unit %s: no case noted %q in %s", u, c.note, c.file)
			continue
		}
		lim := limits(t, paths)
		t.Run(u, func(t *testing.T) {
			for _, p := range caseProblems(serverWith(t, dir, lazy), paths, f, lim) {
				t.Error(p)
			}
			s := serverWith(t, dir, lazy)
			var wg sync.WaitGroup
			problems := make([][]string, 8)
			for i := range problems {
				wg.Go(func() { problems[i] = caseProblems(s, paths, f, lim) })
			}
			wg.Wait()
			for _, p := range slices.Concat(problems...) {
				t.Error("concurrent first use: " + p)
			}
		})
	}
}

func limits(t *testing.T, paths map[string]string) map[string]int {
	t.Helper()
	out := map[string]int{}
	for op, path := range paths {
		if in := batch[op]; in.field != "" {
			out[op] = maxItems(t, path, in.field)
		}
	}
	return out
}

func caseProblems(s *httptest.Server, paths map[string]string, f caseFile, limits map[string]int) []string {
	in, ok := batch[f.Operation]
	if !ok {
		return []string{fmt.Sprintf("no batch field for %s", f.Operation)}
	}
	if in.field == "" {
		var out []string
		for _, c := range f.Cases {
			code, _, body, err := post(s.URL+paths[f.Operation], c["request"])
			var got map[string]any
			if err != nil || code != http.StatusOK || casejson.Decode(body, &got) != nil {
				out = append(out, fmt.Sprintf("%s: status %d %s %v", f.Operation, code, body, err))
				continue
			}
			if !casejson.Matches(got, c, nil, f.Echo) {
				out = append(out, fmt.Sprintf("%s %v:\n got  %v\n want %v", f.Operation, c["note"], got, casejson.Expected(c, nil, f.Echo)))
			}
		}
		return out
	}
	batches := map[string][]map[string]any{}
	var order []string
	for _, c := range f.Cases {
		key, _ := json.Marshal(c["params"])
		if _, ok := batches[string(key)]; !ok {
			order = append(order, string(key))
		}
		batches[string(key)] = append(batches[string(key)], c)
	}
	var out []string
	for _, key := range order {
		for cases := range slices.Chunk(batches[key], limits[f.Operation]) {
			out = append(out, batchProblems(s, paths[f.Operation], f, key, in.field, in.item, cases)...)
		}
	}
	return out
}

func batchProblems(s *httptest.Server, path string, f caseFile, key, field string, keys []string, cases []map[string]any) []string {
	req := map[string]any{}
	if p, ok := cases[0]["params"].(map[string]any); ok {
		maps.Copy(req, p)
	}
	items := []any{}
	for _, c := range cases {
		items = append(items, item(c, keys))
	}
	req[field] = items
	code, _, body, err := post(s.URL+path, req)
	if err != nil || code != http.StatusOK {
		return []string{fmt.Sprintf("%s: status %d %s %v", f.Operation, code, body, err)}
	}
	var got struct{ Results []map[string]any }
	if err := casejson.Decode(body, &got); err != nil {
		return []string{fmt.Sprintf("%s: %v", f.Operation, err)}
	}
	if len(got.Results) != len(cases) {
		return []string{fmt.Sprintf("%s %s: %d results for %d cases", f.Operation, key, len(got.Results), len(cases))}
	}
	var out []string
	for i, c := range cases {
		got.Results[i] = withoutNested(got.Results[i], f.Echo)
		if !casejson.Matches(got.Results[i], c, keys, f.Echo) {
			out = append(out, fmt.Sprintf("%s %v %v %v:\n got  %v\n want %v", f.Operation, c["note"], item(c, keys), c["params"], got.Results[i], casejson.Expected(c, keys, f.Echo)))
		}
	}
	return out
}

// Each case says where its expected values come from (launchpad docs/platform/gears.md section 2.4): source is an
// https URL of the outside source, or reference when the reference implementation in tests/make or the vectors
// in tests/sources gave them. Fields the implementation echoes are listed in the file's echo and not compared.
func TestCaseSources(t *testing.T) {
	_, files := caseFiles(t)
	_, errMake := os.Stat(filepath.Join("tests", "make"))
	_, errSources := os.Stat(filepath.Join("tests", "sources"))
	for _, path := range files {
		f := readCases(t, path)
		for i, c := range f.Cases {
			switch src, _ := c["source"].(string); {
			case strings.HasPrefix(src, "https://"):
			case src == "reference" && (errMake == nil || errSources == nil):
			case src == "reference":
				t.Errorf("%s case %d (%v): source reference, but there is no tests/make or tests/sources", path, i, c["note"])
			default:
				t.Errorf("%s case %d (%v): source %q is neither an https URL nor reference", path, i, c["note"], c["source"])
			}
		}
	}
}

// A generator in tests/make writes the case files it makes into the directory it is given, under the names they
// have in tests/; they must equal the committed ones. It never calls the implementation under test (launchpad
// docs/platform/gears.md section 2.4), which would write the implementation's output back as expected values.
func TestGeneratedCasesAreCurrent(t *testing.T) {
	if _, err := os.Stat(filepath.Join("tests", "make")); os.IsNotExist(err) {
		return
	}
	deps, err := exec.Command("go", "list", "-deps", "-test=false", "./tests/make").Output()
	if err != nil {
		t.Fatalf("go list ./tests/make: %v", err)
	}
	const module = "github.com/ZhijieGears/barcode"
	for _, d := range strings.Fields(string(deps)) {
		if d == module || (strings.HasPrefix(d, module+"/") && !strings.HasPrefix(d, module+"/tests/make") && d != module+"/internal/casejson") {
			t.Errorf("tests/make imports %s: generators do not call the implementation under test", d)
		}
	}
	out := t.TempDir()
	if b, err := exec.Command("go", "run", "./tests/make", out).CombinedOutput(); err != nil {
		t.Fatalf("go run ./tests/make: %v\n%s", err, b)
	}
	made := 0
	err = filepath.WalkDir(out, func(path string, d fs.DirEntry, err error) error {
		if err != nil || d.IsDir() {
			return err
		}
		rel, _ := filepath.Rel(out, path)
		made++
		want, err := os.ReadFile(filepath.Join("tests", rel))
		got, _ := os.ReadFile(path)
		if err != nil || !bytes.Equal(got, want) {
			t.Errorf("tests/%s differs from what tests/make writes (%v): run go run ./tests/make tests and commit", rel, err)
		}
		return nil
	})
	if err != nil || made == 0 {
		t.Errorf("tests/make wrote no files: %v", err)
	}
}

// withoutNested drops the echoed fields inside the result too: the read results give each symbol's position, which
// depends on the reader (read.json's echo, launchpad docs/platform/gears.md section 2.4); TestReadPositions checks it.
func withoutNested(r map[string]any, echo []string) map[string]any {
	var drop func(v any) any
	drop = func(v any) any {
		switch v := v.(type) {
		case map[string]any:
			out := map[string]any{}
			for k, e := range v {
				if !slices.Contains(echo, k) {
					out[k] = drop(e)
				}
			}
			return out
		case []any:
			out := make([]any, len(v))
			for i, e := range v {
				out[i] = drop(e)
			}
			return out
		}
		return v
	}
	m, _ := drop(r).(map[string]any)
	return m
}

func maxItems(t *testing.T, path, field string) int {
	t.Helper()
	b, err := os.ReadFile(filepath.Join("contract", "openapi.yaml"))
	if err != nil {
		t.Fatal(err)
	}
	var doc map[string]any
	if err := yaml.Unmarshal(b, &doc); err != nil {
		t.Fatal(err)
	}
	at := func(v any, keys ...string) any {
		for _, k := range keys {
			m, _ := v.(map[string]any)
			v = m[k]
			if r, _ := v.(map[string]any); r != nil {
				if ref, ok := r["$ref"].(string); ok {
					v = doc
					for _, part := range strings.Split(strings.TrimPrefix(ref, "#/"), "/") {
						m, _ := v.(map[string]any)
						v = m[part]
					}
				}
			}
		}
		return v
	}
	n, ok := at(doc, "paths", path, "post", "requestBody", "content", "application/json", "schema", "properties", field, "maxItems").(int)
	if !ok {
		return math.MaxInt
	}
	return n
}

var rejected = []struct {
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
	{"logo on aztec", "/matrix/encode", map[string]any{"symbology": "aztec", "values": []string{"A"}, "logo": map[string]any{"image": logoPNG()}}},
	{"logo not base64", "/matrix/encode", map[string]any{"symbology": "qr", "values": []string{"A"}, "logo": map[string]any{"image": "!!"}}},
	{"logo not an image", "/matrix/encode", map[string]any{"symbology": "qr", "values": []string{"A"}, "logo": map[string]any{"image": "AAAA"}}},
	{"logo size", "/matrix/encode", map[string]any{"symbology": "qr", "values": []string{"A"}, "logo": map[string]any{"image": logoPNG(), "size": 41}}},
	{"read: no values", "/read", map[string]any{}},
	{"read: empty batch", "/read", map[string]any{"values": []string{}}},
	{"read: too many", "/read", map[string]any{"values": make([]string, 11)}},
	{"read: unknown symbology", "/read", map[string]any{"values": []string{"AAAA"}, "symbologies": []string{"hanxin"}}},
	{"read: repeated symbology", "/read", map[string]any{"values": []string{"AAAA"}, "symbologies": []string{"qr", "qr"}}},
}

func TestRejectedRequests(t *testing.T) {
	server := sync.OnceValue(func() *httptest.Server { return serverWith(t, dataDir(t), gearkit.Config{}) })
	for _, c := range rejected {
		code, ct, body, err := post(server().URL+c.path, c.body)
		var p map[string]any
		_ = json.Unmarshal(body, &p)
		if err != nil || code != http.StatusBadRequest || ct != "application/problem+json" || p["code"] != gearkit.CodeInvalidRequest || p["retryable"] != false {
			t.Errorf("%s: %d %s %s", c.name, code, ct, body)
		}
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
	code, _, body := call(t, s.URL+path, req)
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

func logoPNG() string {
	img := image.NewRGBA(image.Rect(0, 0, 20, 10))
	for i := range img.Pix {
		img.Pix[i] = []byte{0xC0, 0x20, 0x20, 0xFF}[i%4]
	}
	var b bytes.Buffer
	if err := png.Encode(&b, img); err != nil {
		panic(err)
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
	code, _, body := call(t, s.URL+"/matrix/encode", req)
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
			"logo":   map[string]any{"image": logoPNG(), "size": size},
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
