package barcode

import (
	"encoding/json"
	"fmt"
	"maps"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"testing"

	"github.com/ZhijieGears/barcode/internal/casejson"
	"github.com/ZhijieGears/barcode/tests/make/gs1"
)

// referenceFile holds another implementation's outputs for the cases of one case file (launchpad
// docs/platform/gears.md section 2.4, differential checks kept as tests); bench/vectors writes them. NotExpressed are
// the case fields the reference cannot give; an entry's Differs are the fields where it gives another answer, and
// Skip says why an entry is not compared. Each reason is written next to the field.
type referenceFile struct {
	Reference    referenceHeader   `json:"reference"`
	Cases        string            `json:"cases"`
	NotExpressed map[string]string `json:"not_expressed"`
	Entries      []referenceEntry  `json:"entries"`
}

// referenceHeader names the reference exactly as candidates.yaml does, with the version and runtime the outputs came
// from and how it was called (launchpad docs/platform/gears.md section 2.4).
type referenceHeader struct {
	Name     string `json:"name"`
	Version  string `json:"version"`
	Runtime  string `json:"runtime"`
	Settings string `json:"settings"`
}

type referenceEntry struct {
	Params  map[string]any    `json:"params"`
	Value   string            `json:"value"`
	Result  map[string]any    `json:"result"`
	Differs map[string]string `json:"differs"`
	Skip    string            `json:"skip"`
}

func caseKey(params any, value any) string {
	b, _ := json.Marshal([]any{params, value})
	return string(b)
}

var referenceFields = map[string]func(r, c map[string]any) (map[string]bool, error){
	"zxing-cpp": zxingCppAgrees,
	"zint":      zintAgrees,
}

func TestReferenceOutputs(t *testing.T) {
	files, _ := filepath.Glob(filepath.Join("tests", "sources", "*.json"))
	if len(files) != 2*len(referenceFields) {
		t.Fatalf("%d reference files in tests/sources, want one per reference and encode case file", len(files))
	}
	for _, path := range files {
		raw, err := os.ReadFile(path)
		if err != nil {
			t.Fatal(err)
		}
		var r referenceFile
		if err := casejson.Decode(raw, &r); err != nil {
			t.Fatalf("%s: %v", path, err)
		}
		name := strings.TrimSuffix(filepath.Base(path), "-"+r.Cases)
		fields, ok := referenceFields[name]
		if !ok || name == filepath.Base(path) {
			t.Errorf("%s: no reference named %q comparing %s", path, name, r.Cases)
			continue
		}
		if strings.ToLower(r.Reference.Name) != name {
			t.Errorf("%s: the header names %q", path, r.Reference.Name)
		}
		for _, p := range referenceProblems(readCases(t, filepath.Join("tests", "cases", r.Cases)), r, fields) {
			t.Errorf("%s: %s", filepath.Base(path), p)
		}
	}
}

func referenceProblems(f caseFile, r referenceFile, fields func(r, c map[string]any) (map[string]bool, error)) []string {
	byKey := map[string]map[string]any{}
	for _, c := range f.Cases {
		byKey[caseKey(c["params"], c["value"])] = c
	}
	var out []string
	if r.Reference.Name == "" || r.Reference.Version == "" || r.Reference.Runtime == "" {
		out = append(out, "the reference header lacks name, version or runtime")
	}
	for p, why := range r.NotExpressed {
		if why == "" {
			out = append(out, fmt.Sprintf("not_expressed %s without a reason", p))
		}
	}
	seen := map[string]bool{}
	for _, e := range r.Entries {
		k := caseKey(e.Params, e.Value)
		c, ok := byKey[k]
		switch {
		case !ok:
			out = append(out, fmt.Sprintf("%s is not a case of %s", k, r.Cases))
			continue
		case seen[k]:
			out = append(out, fmt.Sprintf("%s twice", k))
			continue
		}
		seen[k] = true
		if e.Skip != "" {
			if len(e.Differs) > 0 || e.Result != nil {
				out = append(out, fmt.Sprintf("%s: skipped, but with a result or differences", k))
			}
			continue
		}
		if e.Result == nil {
			out = append(out, fmt.Sprintf("%s: no result and no reason to skip", k))
			continue
		}
		agree, err := fields(e.Result, c)
		if err != nil {
			out = append(out, fmt.Sprintf("%s: %v; run go run -tags native ./vectors in bench/", k, err))
			continue
		}
		for _, field := range slices.Sorted(maps.Keys(agree)) {
			why, listed := e.Differs[field]
			switch {
			case listed && why == "":
				out = append(out, fmt.Sprintf("%s: %s differs without a reason", k, field))
			case listed && agree[field]:
				out = append(out, fmt.Sprintf("%s: %s is listed as differing but agrees", k, field))
			case !listed && !agree[field]:
				out = append(out, fmt.Sprintf("%s: the reference's %s differs from the case's: %v", k, field, e.Result))
			}
		}
		for field := range e.Differs {
			if _, ok := agree[field]; !ok {
				out = append(out, fmt.Sprintf("%s: %s is listed as differing, but the reference does not express it here", k, field))
			}
		}
	}
	for _, c := range f.Cases {
		if k := caseKey(c["params"], c["value"]); !seen[k] {
			out = append(out, fmt.Sprintf("case %s has no entry", k))
		}
	}
	return out
}

// The format names of zxing-cpp 3.2.1 (core/src/BarcodeFormat.cpp) for each symbology the Gear writes.
var zxingFormat = map[string]string{
	"code128": "Code 128", "gs1-128": "Code 128", "ean-13": "EAN-13", "upc-a": "EAN-13", "ean-8": "EAN-8",
	"upc-e": "UPC-E", "code39": "Code 39", "code39-full-ascii": "Code 39 Extended", "itf": "ITF", "itf-14": "ITF",
	"qr": "QR Code", "gs1-qr": "QR Code", "datamatrix": "Data Matrix", "gs1-datamatrix": "Data Matrix",
	"pdf417": "PDF417", "aztec": "Aztec", "gs1-aztec": "Aztec",
}

// zxingCppAgrees takes what zxing-cpp read from the case's modules drawn as an image: the modules it was given must
// be the case's (else the vector is stale), and "data" agrees when one of the symbols it read means the case
// (launchpad docs/platform/gears.md section 2.4).
func zxingCppAgrees(r, c map[string]any) (map[string]bool, error) {
	if !casejson.Same(r["modules"], c["modules"]) {
		return nil, fmt.Errorf("the modules zxing-cpp read are not the case's")
	}
	reads, _ := r["read"].([]any)
	for _, x := range reads {
		m, _ := x.(map[string]any)
		s := func(k string) string { v, _ := m[k].(string); return v }
		if readMeans(c, s("format"), s("identifier"), s("text"), s("bytes")) {
			return map[string]bool{"data": true}, nil
		}
	}
	return map[string]bool{"data": false}, nil
}

// readMeans tells whether zxing-cpp's reading of a valid case's symbol means the case: the decoded data of a linear
// case (UPC-A read as the EAN-13 with a leading 0, UPC-E as its GTIN-13, ISO/IEC 15420 annex B; an add-on as the ]E3
// symbol, the main data followed by the add-on's), the value of a matrix case (hex input as its bytes; GS1 data as
// its element string under the identifier ]C1, ]Q3, ]d2 or ]z1, ISO/IEC 15424).
func readMeans(c map[string]any, format, identifier, text, bytes string) bool {
	params, _ := c["params"].(map[string]any)
	sym, _ := params["symbology"].(string)
	value, _ := c["value"].(string)
	data, _ := c["data"].(string)
	if format != zxingFormat[sym] {
		return false
	}
	switch {
	case params["input"] == "hex":
		return bytes == strings.ToLower(value)
	case strings.HasPrefix(sym, "gs1-"):
		want := data
		if sym != "gs1-128" {
			want = gs1.ElementString(value)
		}
		return slices.Contains([]string{"]C1", "]Q3", "]d2", "]z1"}, identifier) && text == want
	case data == "":
		return text == value
	}
	if !strings.HasPrefix(sym, "ean-") && !strings.HasPrefix(sym, "upc-") {
		return text == data
	}
	main, addOn, _ := strings.Cut(data, "+")
	switch sym {
	case "upc-a":
		main = "0" + main
	case "upc-e":
		main = gs1.UPCEToGTIN13(main)
	}
	return text == main+addOn
}

// zintAgrees takes Zint's answer for the case asked with the same level, size, mask and ECI: "valid" agrees when
// both encode or both refuse; "modules", for a case both encode, when the symbols are the same up to how each draws
// them. A differing symbol must still have the case's dimensions: a reference choosing another encodation for the
// same symbol size is a difference to explain, one needing another size is not (launchpad docs/platform/gears.md
// section 2.4).
func zintAgrees(r, c map[string]any) (map[string]bool, error) {
	agree := map[string]bool{"valid": r["valid"] == c["valid"]}
	if r["valid"] != true || c["valid"] != true {
		return agree, nil
	}
	params, _ := c["params"].(map[string]any)
	sym, _ := params["symbology"].(string)
	got, want := drawnLikeTheGear(sym, r["modules"]), c["modules"]
	if !casejson.Same(dimensions(got), dimensions(want)) {
		return nil, fmt.Errorf("Zint's symbol has the dimensions %v, the case's %v", dimensions(got), dimensions(want))
	}
	agree["modules"] = casejson.Same(comparable(sym, got), comparable(sym, want))
	return agree, nil
}

// drawnLikeTheGear repeats each row of a Zint PDF417 symbol three times: Zint gives one row per codeword row, the
// Gear draws each 3 modules high (ISO/IEC 15438 sets the row height in modules).
func drawnLikeTheGear(sym string, modules any) any {
	rows, ok := modules.([]any)
	if sym != "pdf417" || !ok {
		return modules
	}
	out := make([]any, 0, 3*len(rows))
	for _, r := range rows {
		out = append(out, r, r, r)
	}
	return out
}

func dimensions(modules any) any {
	switch m := modules.(type) {
	case []any:
		if len(m) == 0 {
			return []any{0}
		}
		s, _ := m[0].(string)
		return []any{len(m), len(s)}
	case string:
		return nil
	}
	return modules
}

var addOnGap = regexp.MustCompile(`0{7,}`)

// comparable leaves out of a linear symbol what the standards let each encoder choose: the gap before an EAN/UPC
// add-on (ISO/IEC 15420 gives a range; Zint leaves 7, the Gear 9) and the width of the wide elements of
// Code 39 (ISO/IEC 16388 gives a range of ratios; Zint draws 2, the Gear 3), so only the order of bars, spaces
// and narrow or wide elements is compared.
func comparable(sym string, modules any) any {
	s, ok := modules.(string)
	if !ok {
		return modules
	}
	s = addOnGap.ReplaceAllString(s, "_")
	if !strings.HasPrefix(sym, "code39") {
		return s
	}
	var b strings.Builder
	for i := 0; i < len(s); {
		j := i
		for j < len(s) && s[j] == s[i] {
			j++
		}
		if j-i == 1 {
			b.WriteString("n")
		} else {
			b.WriteString("w")
		}
		b.WriteByte(s[i])
		i = j
	}
	return b.String()
}
