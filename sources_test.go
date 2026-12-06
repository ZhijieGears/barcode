package barcode

import (
	"encoding/json"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/ZhijieGears/barcode/internal/casejson"
	"github.com/ZhijieGears/barcode/tests/make/gs1"
)

type sourceCase struct {
	Params  map[string]any `json:"params"`
	Value   string         `json:"value"`
	Valid   bool           `json:"valid"`
	Data    string         `json:"data"`
	Modules any            `json:"modules"`
}

func (c sourceCase) key() string {
	b, _ := json.Marshal([]any{c.Params, c.Value})
	return string(b)
}

func sourceFile[T any](t *testing.T, path ...string) []T {
	t.Helper()
	b, err := os.ReadFile(filepath.Join(path...))
	if err != nil {
		t.Fatal(err)
	}
	var out []T
	if err := casejson.Decode(b, &out); err != nil {
		t.Fatalf("%s: %v", filepath.Join(path...), err)
	}
	return out
}

type readBack struct {
	sourceCase
	Read []struct {
		Format, Identifier, Text, Bytes string
	} `json:"read"`
}

// The format names of zxing-cpp 3.2.1 (core/src/BarcodeFormat.cpp) for each symbology the Gear writes.
var zxingFormat = map[string]string{
	"code128": "Code 128", "gs1-128": "Code 128", "ean-13": "EAN-13", "upc-a": "EAN-13", "ean-8": "EAN-8",
	"upc-e": "UPC-E", "code39": "Code 39", "code39-full-ascii": "Code 39 Extended", "itf": "ITF", "itf-14": "ITF",
	"qr": "QR Code", "gs1-qr": "QR Code", "datamatrix": "Data Matrix", "gs1-datamatrix": "Data Matrix",
	"pdf417": "PDF417", "aztec": "Aztec", "gs1-aztec": "Aztec",
}

// readMeans tells whether zxing-cpp's reading of a valid case's symbol means the case: the decoded data of a linear
// case (UPC-A read as the EAN-13 with a leading 0, UPC-E as its GTIN-13, ISO/IEC 15420 annex B; an add-on as the ]E3
// symbol, the main data followed by the add-on's), the value of a matrix case (hex input as its bytes; GS1 data as
// its element string under the identifier ]C1, ]Q3, ]d2 or ]z1, ISO/IEC 15424).
func readMeans(c sourceCase, format, identifier, text, bytes string) bool {
	sym, _ := c.Params["symbology"].(string)
	if format != zxingFormat[sym] {
		return false
	}
	switch {
	case c.Params["input"] == "hex":
		return bytes == strings.ToLower(c.Value)
	case strings.HasPrefix(sym, "gs1-"):
		want := c.Data
		if sym != "gs1-128" {
			want = gs1.ElementString(c.Value)
		}
		return slices.Contains([]string{"]C1", "]Q3", "]d2", "]z1"}, identifier) && text == want
	case c.Data == "":
		return text == c.Value
	}
	if !strings.HasPrefix(sym, "ean-") && !strings.HasPrefix(sym, "upc-") {
		return text == c.Data
	}
	main, addOn, _ := strings.Cut(c.Data, "+")
	switch sym {
	case "upc-a":
		main = "0" + main
	case "upc-e":
		main = gs1.UPCEToGTIN13(main)
	}
	return text == main+addOn
}

// Every valid case but Han Xin Code was drawn from its modules and read back with zxing-cpp; bench/vectors wrote what
// it read into tests/sources/zxing-cpp (launchpad docs/platform/gears.md section 2.4).
func TestCasesReadBackWithZxingCpp(t *testing.T) {
	for _, name := range []string{"encode-linear", "encode-matrix"} {
		back := map[string]readBack{}
		for _, v := range sourceFile[readBack](t, "tests", "sources", "zxing-cpp", name+".json") {
			back[v.key()] = v
		}
		used := 0
		for _, c := range readCases(t, filepath.Join("tests", "cases", name+".json")).Cases {
			var sc sourceCase
			if b, err := json.Marshal(c); err != nil || casejson.Decode(b, &sc) != nil {
				t.Fatalf("case %v", c)
			}
			if !sc.Valid || sc.Params["symbology"] == "hanxin" {
				continue
			}
			v, ok := back[sc.key()]
			if !ok {
				t.Errorf("%s %s: no zxing-cpp vector; run go run -tags native ./vectors in bench/", name, sc.key())
				continue
			}
			used++
			if !casejson.Same(v.Modules, c["modules"]) {
				t.Errorf("%s %s: the modules differ from those zxing-cpp read; run bench/vectors", name, sc.key())
				continue
			}
			if !slices.ContainsFunc(v.Read, func(r struct{ Format, Identifier, Text, Bytes string }) bool {
				return readMeans(sc, r.Format, r.Identifier, r.Text, r.Bytes)
			}) {
				t.Errorf("%s %s: zxing-cpp read %+v", name, sc.key(), v.Read)
			}
		}
		if used != len(back) {
			t.Errorf("%s: %d vectors for %d cases; run bench/vectors", name, len(back), used)
		}
	}
}

// zxing-cpp 3.2.1 has no Han Xin Code reader: every hanxin case has the modules of Zint 2.16.0 with the same version,
// level and mask (tests/sources/zint/encode-hanxin.json).
func TestHanXinCasesAreZints(t *testing.T) {
	zint := map[string]any{}
	for _, v := range sourceFile[struct {
		sourceCase
		Modules any `json:"modules"`
	}](t, "tests", "sources", "zint", "encode-hanxin.json") {
		zint[v.key()] = v.Modules
	}
	n := 0
	for _, c := range readCases(t, filepath.Join("tests", "cases", "encode-matrix.json")).Cases {
		if p, _ := c["params"].(map[string]any); p["symbology"] != "hanxin" || c["valid"] != true {
			continue
		}
		n++
		k := sourceCase{Params: c["params"].(map[string]any), Value: c["value"].(string)}.key()
		if m, ok := zint[k]; !ok || !casejson.Same(m, c["modules"]) {
			t.Errorf("%s: modules differ from Zint's (%v); run bench/vectors", k, ok)
		}
	}
	if n != len(zint) {
		t.Errorf("%d Zint vectors for %d hanxin cases; run bench/vectors", len(zint), n)
	}
}

// Zint 2.16.0 accepts these values, which the Gear refuses on purpose (README): it pads, upper-cases or takes
// characters the standard excludes, which would change or misstate the data.
var refusedThoughZintEncodes = map[string]string{
	`["gs1-128","(10)AB C"]`: "AI 10 takes GS1 AI encodable character set 82, which has no space (GS1 General Specifications 24.0 figure 7.11-1)",
	`["gs1-128","(00)395012340000000014(02)09501101530003(37)24(10)ABC123"]`: "49 data characters with the FNC1 separator; a GS1-128 symbol holds at most 48 (GS1 General Specifications 24.0, GS1-128 symbol size)",
	`["ean-13","59012341234"]`:       "11 digits: Zint pads with 0, which changes the number",
	`["ean-13","5901234123457+123"]`: "an add-on has 2 or 5 digits (ISO/IEC 15420); Zint pads 3 to 5",
	`["upc-e","24252614"]`:           "UPC-E has number system 0 or 1 (GS1 General Specifications 24.0 section 5.2.2.4.2)",
	`["code39","abc"]`:               "Code 39 has no lower case (ISO/IEC 16388); Zint upper-cases it",
	`["itf","12345"]`:                "ITF encodes digit pairs (ISO/IEC 16390); Zint pads with 0, which changes the number",
}

// Every case the Gear refuses was given to Zint 2.16.0 (tests/sources/zint/refused.json): Zint refuses it too,
// or the case is listed above with the reason the Gear is stricter, or Zint could not be asked.
func TestRefusedCasesAgainstZint(t *testing.T) {
	answers := map[string]string{}
	for _, v := range sourceFile[struct {
		sourceCase
		Zint string `json:"zint"`
	}](t, "tests", "sources", "zint", "refused.json") {
		answers[v.key()] = v.Zint
	}
	n, encoded := 0, 0
	for _, name := range []string{"encode-linear", "encode-matrix"} {
		for _, c := range readCases(t, filepath.Join("tests", "cases", name+".json")).Cases {
			if c["valid"] != false {
				continue
			}
			n++
			p, _ := c["params"].(map[string]any)
			k := sourceCase{Params: p, Value: c["value"].(string)}.key()
			short, _ := json.Marshal([]any{p["symbology"], c["value"]})
			a, ok := answers[k]
			_, stricter := refusedThoughZintEncodes[string(short)]
			if a == "encoded" {
				encoded++
			}
			switch {
			case !ok:
				t.Errorf("%s: no Zint answer; run bench/vectors", k)
			case a == "encoded" && !stricter:
				t.Errorf("%s: Zint encodes it and the Gear refuses it without a listed reason", k)
			case a != "encoded" && stricter:
				t.Errorf("%s: listed as refused though Zint encodes it, but Zint refuses it: %s", k, a)
			}
		}
	}
	if n != len(answers) {
		t.Errorf("%d Zint answers for %d refused cases; run bench/vectors", len(answers), n)
	}
	if encoded != len(refusedThoughZintEncodes) {
		t.Errorf("%d refused cases Zint encodes, %d listed", encoded, len(refusedThoughZintEncodes))
	}
}
