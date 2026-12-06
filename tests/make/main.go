// Command make writes tests/cases/read.json into the directory it is given: images of symbols drawn from the modules
// of the encode cases, whose modules are checked against zxing-cpp and Zint by the vectors in tests/sources. Each case
// expects the symbols drawn, as the read operation gives them (ISO/IEC 15424 symbology identifiers; UPC-A as the
// EAN-13 with a leading 0 and UPC-E as its GTIN-13, ISO/IEC 15420 annex B; GS1 data as its element string, GS1
// General Specifications 24.0 section 7.8.5).
package main

import (
	"bytes"
	"encoding/base64"
	"encoding/json"
	"fmt"
	"image"
	"image/color"
	"image/jpeg"
	"image/png"
	"math"
	"os"
	"path/filepath"
	"slices"
	"strings"

	"github.com/ZhijieGears/barcode/internal/casejson"
	"github.com/ZhijieGears/barcode/tests/make/scene"
)

type symbol struct {
	Symbology  string `json:"symbology"`
	Identifier string `json:"identifier"`
	Text       string `json:"text"`
}

type drawn struct {
	symbology, value, ecc string
	read                  symbol
	bitmap                [][]bool
}

var draws = []drawn{
	{symbology: "code128", value: "Code 128"},
	{symbology: "gs1-128", value: "(01)09520123456788(10)ABC123(17)261231"},
	{symbology: "ean-13", value: "590123412345"},
	{symbology: "ean-8", value: "9638507"},
	{symbology: "upc-a", value: "03600029145"},
	{symbology: "upc-e", value: "0425261"},
	{symbology: "code39", value: "CODE 39"},
	{symbology: "itf", value: "1234567890"},
	{symbology: "itf-14", value: "1540014128876"},
	{symbology: "qr", value: "https://example.com/a?b=1"},
	{symbology: "qr", value: "汉字 QR"},
	{symbology: "gs1-qr", value: "(01)09520123456788(10)ABC%12(17)261231"},
	{symbology: "datamatrix", value: "Hello, World!"},
	{symbology: "gs1-datamatrix", value: "(01)09520123456788(10)ABC123(17)261231"},
	{symbology: "pdf417", value: "PDF417 Symbology Standard"},
	{symbology: "aztec", value: "Code 2D!"},
	{symbology: "gs1-aztec", value: "(01)09520123456788(10)ABC123(17)261231"},
}

const (
	code128, qrURL, dataMatrix, gs1DataMatrix, pdf417, aztec = 0, 9, 12, 13, 14, 15
)

type encodeCase struct {
	Params    map[string]any `json:"params"`
	Value     string         `json:"value"`
	Valid     bool           `json:"valid"`
	Data      string         `json:"data"`
	Modules   json.RawMessage
	QuietZone json.RawMessage `json:"quiet_zone"`
}

func main() {
	if len(os.Args) != 2 {
		fmt.Fprintln(os.Stderr, "usage: make DIR")
		os.Exit(2)
	}
	if err := run(os.Args[1]); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}

func run(dir string) error {
	var cases []encodeCase
	for _, f := range []string{"encode-linear.json", "encode-matrix.json"} {
		b, err := os.ReadFile(filepath.Join("tests", "cases", f))
		if err != nil {
			return err
		}
		var file struct{ Cases []encodeCase }
		if err := casejson.Decode(b, &file); err != nil {
			return fmt.Errorf("%s: %w", f, err)
		}
		cases = append(cases, file.Cases...)
	}
	for i := range draws {
		if err := draws[i].fill(cases); err != nil {
			return err
		}
	}
	out := file{
		Operation: "read",
		Note: "Written by tests/make from the modules of the encode cases; each case expects the symbols drawn. " +
			"Positions depend on the reader and are not compared here (echo); TestReadPositions checks them.",
		Echo: []string{"position"},
	}
	for _, d := range draws {
		out.Cases = append(out.Cases, found(d.symbology+" drawn at 3 pixels a module", pngOf(d.scene(3, 0, 0).Img), d.read))
	}
	out.Cases = append(out.Cases,
		found("qr turned 35 degrees and tilted, the far side 0.8 of the near",
			pngOf(draws[qrURL].scene(4, 35*math.Pi/180, 0.2).Img), draws[qrURL].read),
		found("datamatrix light on dark", pngOf(inverted(draws[dataMatrix].scene(3, 0, 0).Img)), draws[dataMatrix].read),
		found("code128 in dark blue on a transparent background", pngOf(blueOnClear(draws[code128].scene(3, 0, 0).Img)),
			draws[code128].read),
		found("aztec as a JPEG photo would be, quality 90", jpegOf(draws[aztec].scene(4, 0, 0).Img), draws[aztec].read),
	)
	multi := scene.New(640, 760, 0)
	multi.Draw(draws[code128].bitmap, 2, 320, 70, 4*math.Pi/180, 0)
	multi.Draw(draws[qrURL].bitmap, 3, 200, 250, 0, 0)
	multi.Draw(draws[gs1DataMatrix].bitmap, 4, 440, 450, -10*math.Pi/180, 0)
	multi.Draw(draws[pdf417].bitmap, 2, 320, 650, 0, 0)
	all := pngOf(multi.Img)
	only := found("the same image, only qr asked for", all, draws[qrURL].read)
	only["params"] = map[string]any{"symbologies": []string{"qr", "micro-qr"}}
	out.Cases = append(out.Cases,
		found("four symbols in one image, given by the top of their corners", all,
			draws[code128].read, draws[qrURL].read, draws[gs1DataMatrix].read, draws[pdf417].read),
		only,
		found("no symbol", pngOf(scene.New(320, 240, 0).Img)),
		unreadable("not an image", base64.StdEncoding.EncodeToString([]byte("GIF89a, or not"))),
		unreadable("not base64", "!!"),
	)
	b, err := json.MarshalIndent(out, "", " ")
	if err != nil {
		return err
	}
	if err := os.MkdirAll(filepath.Join(dir, "cases"), 0o755); err != nil {
		return err
	}
	return os.WriteFile(filepath.Join(dir, "cases", "read.json"), append(b, '\n'), 0o600)
}

type file struct {
	Operation string           `json:"operation"`
	Note      string           `json:"note"`
	Echo      []string         `json:"echo"`
	Cases     []map[string]any `json:"cases"`
}

func found(note, image string, symbols ...symbol) map[string]any {
	if symbols == nil {
		symbols = []symbol{}
	}
	return map[string]any{"note": note, "source": "reference", "value": image, "valid": true, "problems": []string{}, "symbols": symbols}
}

func unreadable(note, value string) map[string]any {
	return map[string]any{"note": note, "source": "reference", "value": value, "valid": false, "problems": []string{"image"}, "symbols": []symbol{}}
}

func (d *drawn) fill(cases []encodeCase) error {
	i := slices.IndexFunc(cases, func(c encodeCase) bool {
		return c.Valid && c.Value == d.value && reflectEqual(c.Params, map[string]any{"symbology": d.symbology})
	})
	if i < 0 {
		return fmt.Errorf("no valid encode case of %s %q with no other parameter", d.symbology, d.value)
	}
	c := cases[i]
	var err error
	if d.bitmap, err = bitmap(c); err != nil {
		return fmt.Errorf("%s %q: %w", d.symbology, d.value, err)
	}
	d.read = readOf(d.symbology, d.value, c.Data)
	return nil
}

func reflectEqual(a, b map[string]any) bool {
	x, _ := json.Marshal(a)
	y, _ := json.Marshal(b)
	return bytes.Equal(x, y)
}

// ISO/IEC 15424 symbology identifiers: ]C1, ]Q3, ]d2 and ]z1 mark GS1 data, ]E4 is EAN-8, ]I1 an ITF with its check
// digit validated, as ITF-14 is.
func readOf(sym, value, data string) symbol {
	switch sym {
	case "code128":
		return symbol{sym, "]C0", data}
	case "gs1-128":
		return symbol{sym, "]C1", data}
	case "ean-13":
		return symbol{sym, "]E0", data}
	case "ean-8":
		return symbol{sym, "]E4", data}
	case "upc-a":
		return symbol{"ean-13", "]E0", "0" + data}
	case "upc-e":
		return symbol{sym, "]E0", upcEToGTIN13(data)}
	case "code39":
		return symbol{sym, "]A0", data}
	case "itf":
		return symbol{sym, "]I0", data}
	case "itf-14":
		return symbol{"itf", "]I1", data}
	case "qr":
		return symbol{sym, "]Q1", value}
	case "gs1-qr":
		return symbol{sym, "]Q3", elementString(value)}
	case "datamatrix":
		return symbol{sym, "]d1", value}
	case "gs1-datamatrix":
		return symbol{sym, "]d2", elementString(value)}
	case "pdf417":
		return symbol{sym, "]L2", value}
	case "aztec":
		return symbol{sym, "]z0", value}
	}
	return symbol{"gs1-aztec", "]z1", elementString(value)}
}

// upcEToGTIN13 expands a UPC-E number (number system, six digits, check digit) to the UPC-A number it stands for
// with a leading 0, GS1 General Specifications 24.0 figure 5.2.2.4.2-2.
func upcEToGTIN13(e string) string {
	d := e[1:7]
	var mfr, item string
	switch d[5] {
	case '0', '1', '2':
		mfr, item = d[0:2]+d[5:6]+"00", "00"+d[2:5]
	case '3':
		mfr, item = d[0:3]+"00", "000"+d[3:5]
	case '4':
		mfr, item = d[0:4]+"0", "0000"+d[4:5]
	default:
		mfr, item = d[0:5], "0000"+d[5:6]
	}
	return "0" + e[0:1] + mfr + item + e[7:8]
}

// GS1 General Specifications 24.0 figure 7.8.5-2: the AIs of predefined length, after whose data no GS follows.
var predefined = []string{"00", "01", "02", "03", "04", "11", "12", "13", "14", "15", "16", "17", "18", "19", "20",
	"31", "32", "33", "34", "35", "36", "41"}

func elementString(value string) string {
	var parts [][2]string
	for rest := value; rest != ""; {
		ai, after, _ := strings.Cut(rest[1:], ")")
		data, next, found := strings.Cut(after, "(")
		parts = append(parts, [2]string{ai, data})
		rest = ""
		if found {
			rest = "(" + next
		}
	}
	var b strings.Builder
	for i, p := range parts {
		b.WriteString(p[0] + p[1])
		if i < len(parts)-1 && !slices.Contains(predefined, p[0][:2]) {
			b.WriteByte(0x1d)
		}
	}
	return b.String()
}

func bitmap(c encodeCase) ([][]bool, error) {
	var linear string
	if json.Unmarshal(c.Modules, &linear) == nil {
		var q [2]int
		if err := json.Unmarshal(c.QuietZone, &q); err != nil {
			return nil, err
		}
		w := q[0] + len(linear) + q[1]
		h := max(30, w/4)
		rows := make([][]bool, h+20)
		for y := range rows {
			rows[y] = make([]bool, w)
			if y < 10 || y >= h+10 {
				continue
			}
			for x, m := range linear {
				rows[y][q[0]+x] = m == '1'
			}
		}
		return rows, nil
	}
	var grid []string
	var q int
	if err := json.Unmarshal(c.Modules, &grid); err != nil {
		return nil, err
	}
	if err := json.Unmarshal(c.QuietZone, &q); err != nil {
		return nil, err
	}
	q = max(q, 2)
	rows := make([][]bool, len(grid)+2*q)
	for y := range rows {
		rows[y] = make([]bool, len(grid[0])+2*q)
		if y < q || y >= len(grid)+q {
			continue
		}
		for x, m := range grid[y-q] {
			rows[y][q+x] = m == '1'
		}
	}
	return rows, nil
}

func (d drawn) scene(px, angle, tilt float64) *scene.Scene {
	bm := d.bitmap
	w, h := int(float64(len(bm[0]))*px)+24, int(float64(len(bm))*px)+24
	if angle != 0 {
		diag := int(math.Hypot(float64(len(bm)), float64(len(bm[0]))) * px)
		w, h = diag+24, diag+24
	}
	s := scene.New(w, h, 0)
	s.Draw(bm, px, s.CX(), s.CY(), angle, tilt)
	return s
}

func inverted(g *image.Gray) *image.Gray {
	for i, p := range g.Pix {
		g.Pix[i] = 255 - p
	}
	return g
}

func blueOnClear(g *image.Gray) image.Image {
	out := image.NewNRGBA(g.Rect)
	for i, p := range g.Pix {
		out.Set(i%g.Rect.Dx(), i/g.Rect.Dx(), color.NRGBA{0x10, 0x20, 0x60, 255 - p})
	}
	return out
}

func pngOf(img image.Image) string {
	var b bytes.Buffer
	if err := (&png.Encoder{CompressionLevel: png.BestCompression}).Encode(&b, img); err != nil {
		panic(err)
	}
	return base64.StdEncoding.EncodeToString(b.Bytes())
}

func jpegOf(img image.Image) string {
	var b bytes.Buffer
	if err := jpeg.Encode(&b, img, &jpeg.Options{Quality: 90}); err != nil {
		panic(err)
	}
	return base64.StdEncoding.EncodeToString(b.Bytes())
}
