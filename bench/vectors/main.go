//go:build native

// Command vectors writes the reference vectors of the encode cases into ../tests/sources (launchpad
// docs/platform/gears.md section 2.4): every valid case's modules drawn and read back with zxing-cpp 3.2.1
// (bench/zxingcpp), Han Xin Code, which zxing-cpp does not read, encoded by Zint 2.16.0 (bench/zint) with the case's
// version, level and mask, and Zint's answer to every case the Gear refuses. Run in bench/ with
// go run -tags native ./vectors after changing the cases; the root module's tests compare the cases with them.
package main

import (
	"encoding/hex"
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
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
	Mask      int             `json:"mask"`
	ECI       *int            `json:"eci"`
}

type read struct {
	Format     string `json:"format"`
	Identifier string `json:"identifier"`
	Text       string `json:"text"`
	Bytes      string `json:"bytes"`
}

type readBack struct {
	Params  map[string]any  `json:"params"`
	Value   string          `json:"value"`
	Modules json.RawMessage `json:"modules"`
	Read    []read          `json:"read"`
}

type zintEncoded struct {
	Params  map[string]any `json:"params"`
	Value   string         `json:"value"`
	Modules []string       `json:"modules"`
}

type zintAnswer struct {
	Params map[string]any `json:"params"`
	Value  string         `json:"value"`
	Zint   string         `json:"zint"`
}

func main() {
	if err := run(); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}

func run() error {
	sources := filepath.Join("..", "tests", "sources")
	var hanxin []zintEncoded
	var refused []zintAnswer
	for _, name := range []string{"encode-linear", "encode-matrix"} {
		cases, err := readCases(name + ".json")
		if err != nil {
			return err
		}
		var back []readBack
		for _, c := range cases {
			sym, _ := c.Params["symbology"].(string)
			switch {
			case !c.Valid:
				refused = append(refused, zintAnswer{c.Params, c.Value, zintAnswerTo(c)})
			case sym == "hanxin":
				rows, err := zintHanXin(c)
				if err != nil {
					return fmt.Errorf("zint hanxin %q: %w", c.Value, err)
				}
				hanxin = append(hanxin, zintEncoded{c.Params, c.Value, rows})
			default:
				gray, w, h, err := draw(c)
				if err != nil {
					return fmt.Errorf("%s %q: %w", sym, c.Value, err)
				}
				var rs []read
				for _, r := range zxingcpp.Verify(gray, w, h) {
					rs = append(rs, read{r.Format, r.Identifier, r.Text, hex.EncodeToString(r.Bytes)})
				}
				back = append(back, readBack{c.Params, c.Value, c.Modules, rs})
			}
		}
		if err := write(filepath.Join(sources, "zxing-cpp", name+".json"), back); err != nil {
			return err
		}
	}
	if err := write(filepath.Join(sources, "zint", "encode-hanxin.json"), hanxin); err != nil {
		return err
	}
	return write(filepath.Join(sources, "zint", "refused.json"), refused)
}

func readCases(file string) ([]encodeCase, error) {
	b, err := os.ReadFile(filepath.Join("..", "tests", "cases", file))
	if err != nil {
		return nil, err
	}
	var f struct{ Cases []encodeCase }
	return f.Cases, json.Unmarshal(b, &f)
}

func write(path string, v any) error {
	b, err := json.MarshalIndent(v, "", " ")
	if err != nil {
		return err
	}
	if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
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

func zintHanXin(c encodeCase) ([]string, error) {
	version, err := strconv.Atoi(c.Size)
	if err != nil {
		return nil, err
	}
	o := zint.Options{Symbology: zint.HanXin, InputMode: zint.UnicodeMode, Option1: int(c.ECC[1] - '0'), Option2: version,
		Option3: (c.Mask + 1) << 8}
	if c.ECI != nil {
		o.ECI = *c.ECI
	}
	data := []byte(c.Value)
	if c.Params["input"] == "hex" {
		o.InputMode = zint.DataMode
		if data, err = hex.DecodeString(c.Value); err != nil {
			return nil, err
		}
	}
	rows, err := zint.New().Encode(o, data)
	if err != nil {
		return nil, err
	}
	out := make([]string, len(rows))
	for i, r := range rows {
		b := make([]byte, len(r))
		for k, v := range r {
			b[k] = '0' + v
		}
		out[i] = string(b)
	}
	return out, nil
}

// zintAnswerTo encodes a case the Gear refuses with Zint 2.16.0, the symbology and options mapped as in bench/adapt/zint:
// Zint's error, or "encoded". The logo is the Gear's own (Zint has none), so those cases are not asked.
func zintAnswerTo(c encodeCase) string {
	if _, ok := c.Params["logo"]; ok {
		return "not asked: Zint draws no logo"
	}
	sym, _ := c.Params["symbology"].(string)
	o := zint.Options{InputMode: zint.UnicodeMode}
	v := c.Value
	switch sym {
	case "code128":
		o.Symbology = zint.Code128
	case "gs1-128":
		o.Symbology, o.InputMode = zint.GS1128, zint.GS1Mode
		v = strings.NewReplacer("(", "[", ")", "]", `\(`, "(").Replace(v)
	case "ean-13":
		o.Symbology = zint.EAN13
	case "upc-a":
		o.Symbology = zint.UPCA
	case "upc-e":
		o.Symbology = zint.UPCE
	case "code39":
		o.Symbology = zint.Code39
	case "code39-full-ascii":
		o.Symbology = zint.ExCode39
	case "itf":
		o.Symbology = zint.C25Inter
	case "itf-14":
		o.Symbology = zint.ITF14
	case "qr", "gs1-qr":
		o.Symbology = zint.QRCode
	case "datamatrix":
		o.Symbology, o.Option3 = zint.DataMatrix, zint.DMSquare
		if s, ok := c.Params["size"].(string); ok {
			o.Option2 = dataMatrixSize(s)
		}
	case "pdf417":
		o.Symbology = zint.PDF417
		if e, ok := c.Params["ecc"].(string); ok {
			o.Option1 = int(e[0] - '0')
		}
	case "aztec":
		o.Symbology = zint.Aztec
		if s, ok := c.Params["size"].(string); ok && strings.HasPrefix(s, "c") {
			n, _ := strconv.Atoi(s[1:])
			o.Option2 = n
		}
	}
	if strings.HasPrefix(sym, "gs1-") {
		o.InputMode = zint.GS1Mode
		v = strings.NewReplacer("(", "[", ")", "]").Replace(v)
	}
	if e, ok := c.Params["eci"].(float64); ok {
		o.ECI = int(e)
	}
	data := []byte(v)
	if c.Params["input"] == "hex" {
		o.InputMode = zint.DataMode
		b, err := hex.DecodeString(v)
		if err != nil {
			return "not asked: the value is not hex, Zint takes bytes"
		}
		data = b
	}
	if _, err := zint.New().Encode(o, data); err != nil {
		return err.Error()
	}
	return "encoded"
}

// dataMatrixSize is Zint's option_2 for an ECC 200 square size, Zint 2.16.0 docs/manual.txt table 6.6.2: 1 is 10x10
// up to 24 for 144x144.
func dataMatrixSize(s string) int {
	squares := []int{10, 12, 14, 16, 18, 20, 22, 24, 26, 32, 36, 40, 44, 48, 52, 64, 72, 80, 88, 96, 104, 120, 132, 144}
	n, _ := strconv.Atoi(strings.Split(s, "x")[0])
	for i, v := range squares {
		if v == n {
			return i + 1
		}
	}
	return 0
}
