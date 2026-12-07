//go:build native

// Command vectors writes the outputs of the reference implementations for every encode case into ../tests/sources
// (launchpad docs/platform/gears.md section 2.4): tests/sources/zxing-cpp-<case file> holds what zxing-cpp 3.2.1
// (bench/zxingcpp) reads from each valid case's modules drawn as an image, tests/sources/zint-<case file> what
// Zint 2.16.0 (bench/zint) encodes for each case with the options the case gives or the Gear chose (or Zint's
// error). The differences and skips written by hand in the current files are kept by case; the root module's
// tests (reference_test.go) compare the entries with the cases. Run in bench/ with go run -tags native ./vectors
// after changing the cases or a reference's version.
package main

import (
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"slices"
	"strconv"
	"strings"

	"github.com/ZhijieGears/barcode/bench/zint"
	"github.com/ZhijieGears/barcode/bench/zxingcpp"
)

type encodeCase struct {
	Params    map[string]any  `json:"params"`
	Value     string          `json:"value"`
	Valid     bool            `json:"valid"`
	Modules   json.RawMessage `json:"modules"`
	QuietZone json.RawMessage `json:"quiet_zone"`
	ECC       string          `json:"ecc"`
	Size      string          `json:"size"`
	Mask      *int            `json:"mask"`
	ECI       *int            `json:"eci"`
}

// header names the reference exactly as candidates.yaml does, with its version and runtime and how it is called
// (launchpad docs/platform/gears.md section 2.4).
type header struct {
	Name     string `json:"name"`
	Version  string `json:"version"`
	Runtime  string `json:"runtime"`
	Settings string `json:"settings,omitempty"`
}

type file struct {
	Reference    header            `json:"reference"`
	Cases        string            `json:"cases"`
	NotExpressed map[string]string `json:"not_expressed,omitempty"`
	Entries      []entry           `json:"entries"`
}

type entry struct {
	Params  map[string]any    `json:"params"`
	Value   string            `json:"value"`
	Result  map[string]any    `json:"result,omitempty"`
	Differs map[string]string `json:"differs,omitempty"`
	Skip    string            `json:"skip,omitempty"`
}

type read struct {
	Format     string `json:"format"`
	Identifier string `json:"identifier"`
	Text       string `json:"text"`
	Bytes      string `json:"bytes"`
}

var zxingCpp = header{
	Name: "zxing-cpp", Version: "3.2.1", Runtime: "C++20 through cgo, Go 1.27",
	Settings: "bench/zxingcpp: ReadBarcodes with the EAN add-on read, plain text",
}

var zintRef = header{Name: "Zint", Version: "2.16.0", Runtime: "C through cgo, Go 1.27", Settings: "bench/zint: ZBarcode_Encode"}

func main() {
	if err := run(); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}

func run() error {
	for _, name := range []string{"encode-linear.json", "encode-matrix.json"} {
		cases, err := readCases(name)
		if err != nil {
			return err
		}
		back := file{Reference: zxingCpp, Cases: name, NotExpressed: map[string]string{
			"problems": "a reader sees a symbol, not the Gear's notes on the value",
		}}
		enc := file{Reference: zintRef, Cases: name, NotExpressed: map[string]string{
			"data":       "Zint returns the modules only; the data they hold is what zxing-cpp reads back",
			"text":       "Zint returns the modules only, not the human readable text",
			"problems":   "Zint answers with an error message of its own, not the Gear's problem codes",
			"quiet_zone": "Zint's quiet zones are rendering options, not part of the encoded modules",
			"ecc":        "pinned from the case: Zint is asked for the same level", "size": "pinned from the case: Zint is asked for the same size",
			"mask": "pinned from the case: Zint is asked for the same mask", "eci": "pinned from the case: Zint is asked for the same ECI",
		}}
		for _, c := range cases {
			back.Entries = append(back.Entries, zxingEntry(c))
			e, err := zintEntry(c)
			if err != nil {
				return err
			}
			enc.Entries = append(enc.Entries, e)
		}
		for _, f := range []file{back, enc} {
			if err := write(f); err != nil {
				return err
			}
		}
	}
	return nil
}

func zxingEntry(c encodeCase) entry {
	e := entry{Params: c.Params, Value: c.Value}
	switch {
	case !c.Valid:
		e.Skip = "the Gear refuses the value: there are no modules to read"
		return e
	case c.Params["symbology"] == "hanxin":
		e.Skip = "zxing-cpp 3.2.1 has no Han Xin Code reader (zint-encode-matrix.json compares the modules with Zint's)"
		return e
	}
	gray, w, h, err := draw(c)
	if err != nil {
		e.Skip = "not drawn: " + err.Error()
		return e
	}
	rs := []read{}
	for _, r := range zxingcpp.Verify(gray, w, h) {
		rs = append(rs, read{r.Format, r.Identifier, r.Text, hex.EncodeToString(r.Bytes)})
	}
	var modules any
	_ = json.Unmarshal(c.Modules, &modules)
	e.Result = map[string]any{"modules": modules, "read": rs}
	return e
}

func zintEntry(c encodeCase) (entry, error) {
	e := entry{Params: c.Params, Value: c.Value}
	if _, ok := c.Params["logo"]; ok {
		e.Skip = "the logo is the Gear's own: Zint draws none"
		return e, nil
	}
	o, data, err := zintOptions(c)
	if err != nil {
		e.Skip = "not asked: " + err.Error()
		return e, nil
	}
	rows, err := zint.New().Encode(o, data)
	if err != nil {
		e.Result = map[string]any{"valid": false, "error": err.Error()}
		return e, nil
	}
	out := make([]string, len(rows))
	for i, r := range rows {
		b := make([]byte, len(r))
		for k, v := range r {
			b[k] = '0' + v
		}
		out[i] = string(b)
	}
	e.Result = map[string]any{"valid": true}
	if lineCase(c) {
		e.Result["modules"] = out[0]
	} else {
		e.Result["modules"] = out
	}
	return e, nil
}

func lineCase(c encodeCase) bool {
	var s string
	return json.Unmarshal(c.Modules, &s) == nil || slices.Contains([]string{
		"code128", "gs1-128", "ean-13", "upc-a", "ean-8",
		"upc-e", "code39", "code39-full-ascii", "itf", "itf-14",
	}, fmt.Sprint(c.Params["symbology"]))
}

// zintOptions maps a case to Zint's options: the symbology, the options the request sets and, for a valid case,
// the level, size, mask and ECI the Gear reports, so that both encode the same symbol (Zint 2.16.0
// docs/manual.txt, section 6 for each symbology's option_1, option_2 and option_3).
func zintOptions(c encodeCase) (zint.Options, []byte, error) {
	sym, _ := c.Params["symbology"].(string)
	o := zint.Options{InputMode: zint.UnicodeMode}
	v := c.Value
	param := func(k string) string { s, _ := c.Params[k].(string); return s }
	ecc, size := param("ecc"), param("size")
	if c.Valid {
		ecc, size = c.ECC, c.Size
	}
	switch sym {
	case "code128":
		o.Symbology = zint.Code128
	case "gs1-128":
		o.Symbology = zint.GS1128
		v = strings.ReplaceAll(v, `\(`, "\x00")
	case "ean-13":
		o.Symbology = zint.EAN13
	case "upc-a":
		o.Symbology = zint.UPCA
	case "ean-8":
		o.Symbology = zint.EAN8
	case "upc-e":
		o.Symbology = zint.UPCE
	case "code39", "code39-full-ascii":
		o.Symbology = zint.Code39
		if sym == "code39-full-ascii" {
			o.Symbology = zint.ExCode39
		}
		if c.Params["add_check"] == true {
			o.Option2 = 1
		}
	case "itf":
		o.Symbology = zint.C25Inter
		if c.Params["add_check"] == true {
			o.Option2 = 1
		}
	case "itf-14":
		o.Symbology = zint.ITF14
	case "qr", "gs1-qr":
		o.Symbology = zint.QRCode
		if ecc != "" {
			o.Option1 = strings.Index("LMQH", ecc) + 1
		}
		o.Option2, _ = strconv.Atoi(size)
	case "datamatrix", "gs1-datamatrix":
		o.Symbology, o.Option3 = zint.DataMatrix, zint.DMSquare
		if size != "" {
			n := dataMatrixSize(size)
			if n == 0 {
				return o, nil, fmt.Errorf("no Zint Data Matrix size %s", size)
			}
			o.Option2 = n
			if n > 24 {
				o.Option3 = 0
			}
		} else if c.Params["shape"] == "rectangle" {
			o.Option3 = 0
		}
	case "pdf417":
		o.Symbology = zint.PDF417
		if ecc != "" {
			o.Option1 = int(ecc[0] - '0')
		}
		if cols, rows, ok := strings.Cut(size, "x"); ok {
			o.Option2, _ = strconv.Atoi(cols)
			o.Option3, _ = strconv.Atoi(rows)
		} else if n, ok := c.Params["columns"].(float64); ok {
			o.Option2 = int(n)
		}
	case "aztec", "gs1-aztec":
		o.Symbology = zint.Aztec
		if n, err := strconv.Atoi(strings.TrimPrefix(size, "c")); err == nil {
			o.Option2 = n
			if !strings.HasPrefix(size, "c") {
				o.Option2 = n + 4
			}
		} else if size == "" {
			o.Option1 = map[string]int{"10": 1, "23": 2, "36": 3, "50": 4}[ecc]
		}
	case "hanxin":
		o.Symbology = zint.HanXin
		if len(ecc) == 2 {
			o.Option1 = int(ecc[1] - '0')
		}
		o.Option2, _ = strconv.Atoi(size)
	default:
		return o, nil, fmt.Errorf("no Zint symbology %s", sym)
	}
	if c.Mask != nil {
		o.Option3 = (*c.Mask + 1) << 8
	} else if m, ok := c.Params["mask"].(float64); ok {
		o.Option3 = (int(m) + 1) << 8
	}
	if strings.HasPrefix(sym, "gs1-") {
		o.InputMode = zint.GS1Mode
		v = strings.NewReplacer("(", "[", ")", "]").Replace(v)
		v = strings.ReplaceAll(v, "\x00", "(")
	}
	switch {
	case c.ECI != nil:
		o.ECI = *c.ECI
	case c.Params["eci"] != nil:
		e, _ := c.Params["eci"].(float64)
		o.ECI = int(e)
	}
	data := []byte(v)
	if c.Params["input"] == "hex" {
		o.InputMode = zint.DataMode
		b, err := hex.DecodeString(v)
		if err != nil {
			return o, nil, errors.New("the value is not hex, Zint takes bytes")
		}
		data = b
	}
	return o, data, nil
}

// dataMatrixSize is Zint's option_2 for an ECC 200 size, Zint 2.16.0 docs/manual.txt table 6.6.2: 1 is 10x10 up to
// 24 for 144x144, then 25 to 30 for the rectangles 8x18 to 16x48.
func dataMatrixSize(s string) int {
	sizes := []string{
		"10x10", "12x12", "14x14", "16x16", "18x18", "20x20", "22x22", "24x24", "26x26", "32x32",
		"36x36", "40x40", "44x44", "48x48", "52x52", "64x64", "72x72", "80x80", "88x88", "96x96", "104x104",
		"120x120", "132x132", "144x144", "8x18", "8x32", "12x26", "12x36", "16x36", "16x48",
	}
	return slices.Index(sizes, s) + 1
}

func readCases(name string) ([]encodeCase, error) {
	b, err := os.ReadFile(filepath.Join("..", "tests", "cases", name))
	if err != nil {
		return nil, err
	}
	var f struct{ Cases []encodeCase }
	return f.Cases, json.Unmarshal(b, &f)
}

func key(params map[string]any, value string) string {
	b, _ := json.Marshal([]any{params, value})
	return string(b)
}

func write(f file) error {
	short := strings.ToLower(f.Reference.Name)
	path := filepath.Join("..", "tests", "sources", short+"-"+f.Cases)
	if b, err := os.ReadFile(path); err == nil {
		var old file
		if err := json.Unmarshal(b, &old); err != nil {
			return fmt.Errorf("%s: %w", path, err)
		}
		kept := map[string]entry{}
		for _, e := range old.Entries {
			kept[key(e.Params, e.Value)] = e
		}
		for i, e := range f.Entries {
			if o, ok := kept[key(e.Params, e.Value)]; ok {
				f.Entries[i].Differs = o.Differs
				if e.Skip == "" && o.Skip != "" {
					f.Entries[i].Skip, f.Entries[i].Result = o.Skip, nil
				}
			}
		}
	}
	b, err := json.MarshalIndent(f, "", " ")
	if err != nil {
		return err
	}
	return os.WriteFile(path, append(b, '\n'), 0o600)
}

const px = 3

func draw(c encodeCase) ([]byte, int, int, error) {
	var grid []string
	q := 2
	var linear string
	if json.Unmarshal(c.Modules, &linear) == nil {
		var lr [2]int
		if err := json.Unmarshal(c.QuietZone, &lr); err != nil {
			return nil, 0, 0, err
		}
		row := strings.Repeat("0", lr[0]) + linear + strings.Repeat("0", lr[1])
		for range 15 {
			grid = append(grid, row)
		}
	} else {
		if err := json.Unmarshal(c.Modules, &grid); err != nil {
			return nil, 0, 0, err
		}
		var mq int
		if err := json.Unmarshal(c.QuietZone, &mq); err != nil {
			return nil, 0, 0, err
		}
		q = max(mq, 2)
	}
	w, h := (len(grid[0])+2*q)*px, (len(grid)+2*q)*px
	gray := make([]byte, w*h)
	for i := range gray {
		gray[i] = 255
	}
	for y, r := range grid {
		for x, m := range r {
			if m != '1' {
				continue
			}
			for dy := range px {
				for dx := range px {
					gray[((y+q)*px+dy)*w+(x+q)*px+dx] = 0
				}
			}
		}
	}
	return gray, w, h, nil
}
