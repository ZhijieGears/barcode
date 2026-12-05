package compare

import (
	"bytes"
	"encoding/base64"
	"image"
	"image/color"
	"image/jpeg"
	"image/png"
	"math"
)

type ReadSymbol struct {
	Symbology  string `json:"symbology"`
	Identifier string `json:"identifier"`
	Text       string `json:"text"`
}

type ReadCase struct {
	Note        string       `json:"note"`
	Symbologies []string     `json:"symbologies,omitempty"`
	Value       string       `json:"value"`
	Valid       bool         `json:"valid"`
	Problems    []string     `json:"problems"`
	Symbols     []ReadSymbol `json:"symbols"`
}

type drawn struct {
	v      symbolValue
	symbol ReadSymbol
}

// readDrawn are the symbols of the read cases, each with the symbology, identifier and text the contract gives for
// it: UPC-A is EAN-13 with a leading 0 and UPC-E gives its GTIN-13 (ISO/IEC 15420 annex B, ]E0 is 13 digits), ITF-14
// is ITF with its check digit validated (ISO/IEC 16390 ]I1), the identifier is that of the text with the ECI applied.
var readDrawn = []drawn{
	{symbolValue{symbology: "code128", value: "Gear 128"}, ReadSymbol{"code128", "]C0", "Gear 128"}},
	{symbolValue{symbology: "gs1-128", value: "(01)09520123456788(10)ABC123(21)X"}, ReadSymbol{"gs1-128", "]C1", "0109520123456788" + "10ABC123\x1d21X"}},
	{symbolValue{symbology: "ean-13", value: "590123412345"}, ReadSymbol{"ean-13", "]E0", "5901234123457"}},
	{symbolValue{symbology: "ean-8", value: "9638507"}, ReadSymbol{"ean-8", "]E4", "96385074"}},
	{symbolValue{symbology: "upc-a", value: "03600029145"}, ReadSymbol{"ean-13", "]E0", "0036000291452"}},
	{symbolValue{symbology: "upc-e", value: "0425261"}, ReadSymbol{"upc-e", "]E0", "0042100005264"}},
	{symbolValue{symbology: "code39", value: "GEAR-39"}, ReadSymbol{"code39", "]A0", "GEAR-39"}},
	{symbolValue{symbology: "itf", value: "12345678"}, ReadSymbol{"itf", "]I0", "12345678"}},
	{symbolValue{symbology: "itf-14", value: "0952012345678"}, ReadSymbol{"itf", "]I1", "09520123456788"}},
	{symbolValue{symbology: "qr", value: "https://example.com/gear", ecc: "M"}, ReadSymbol{"qr", "]Q1", "https://example.com/gear"}},
	{symbolValue{symbology: "qr", value: "Größe 条码", ecc: "M"}, ReadSymbol{"qr", "]Q1", "Größe 条码"}},
	{symbolValue{symbology: "gs1-qr", value: "(01)09520123456788(17)261231", ecc: "M"}, ReadSymbol{"gs1-qr", "]Q3", "010952012345678817261231"}},
	{symbolValue{symbology: "datamatrix", value: "Gear DataMatrix"}, ReadSymbol{"datamatrix", "]d1", "Gear DataMatrix"}},
	{symbolValue{symbology: "gs1-datamatrix", value: "(01)09520123456788(10)LOT7"}, ReadSymbol{"gs1-datamatrix", "]d2", "010952012345678810LOT7"}},
	{symbolValue{symbology: "pdf417", value: "Gear PDF417 0123456789"}, ReadSymbol{"pdf417", "]L2", "Gear PDF417 0123456789"}},
	{symbolValue{symbology: "aztec", value: "Gear Aztec"}, ReadSymbol{"aztec", "]z0", "Gear Aztec"}},
	{symbolValue{symbology: "gs1-aztec", value: "(01)09520123456788(10)AZ"}, ReadSymbol{"gs1-aztec", "]z1", "010952012345678810AZ"}},
}

func readScene(bm [][]bool, px, angle, tilt float64) *scene {
	d := math.Hypot(float64(len(bm)), float64(len(bm[0]))) * px
	w, h := int(d)+24, int(d)+24
	if angle == 0 {
		w, h = int(float64(len(bm[0]))*px)+24, int(float64(len(bm))*px)+24
	}
	s := newScene(w, h, 0)
	s.draw(bm, px, s.cx(), s.cy(), angle, tilt)
	return s
}

func pngOf(img image.Image) string {
	var b bytes.Buffer
	if err := (&png.Encoder{CompressionLevel: png.BestCompression}).Encode(&b, img); err != nil {
		panic(err)
	}
	return base64.StdEncoding.EncodeToString(b.Bytes())
}

func valid(syms ...ReadSymbol) ReadCase {
	if syms == nil {
		syms = []ReadSymbol{}
	}
	return ReadCase{Valid: true, Problems: []string{}, Symbols: syms}
}

func ReadCases() []ReadCase {
	var out []ReadCase
	bitmap := func(i int) [][]bool { return symbolBitmap(readDrawn[i].v) }
	for _, d := range readDrawn {
		c := valid(d.symbol)
		c.Note = d.symbol.Symbology + " drawn at 3 pixels a module"
		c.Value = pngOf(readScene(symbolBitmap(d.v), 3, 0, 0).img)
		out = append(out, c)
	}

	tilted := valid(readDrawn[9].symbol)
	tilted.Note = "qr turned 35 degrees and tilted, the far side 0.8 of the near"
	tilted.Value = pngOf(readScene(bitmap(9), 4, 35*math.Pi/180, 0.2).img)
	out = append(out, tilted)

	inverted := valid(readDrawn[12].symbol)
	inverted.Note = "datamatrix light on dark"
	s := readScene(bitmap(12), 3, 0, 0)
	for i, p := range s.img.Pix {
		s.img.Pix[i] = 255 - p
	}
	inverted.Value = pngOf(s.img)
	out = append(out, inverted)

	colour := valid(readDrawn[0].symbol)
	colour.Note = "code128 in dark blue on a transparent background"
	g := readScene(bitmap(0), 3, 0, 0).img
	rgba := image.NewNRGBA(g.Rect)
	for i, p := range g.Pix {
		ink := uint8(255 - p)
		rgba.Set(i%g.Rect.Dx(), i/g.Rect.Dx(), color.NRGBA{0x10, 0x20, 0x60, ink})
	}
	colour.Value = pngOf(rgba)
	out = append(out, colour)

	jpg := valid(readDrawn[15].symbol)
	jpg.Note = "aztec as a JPEG photo would be, quality 90"
	var b bytes.Buffer
	if err := jpeg.Encode(&b, readScene(bitmap(15), 4, 0, 0).img, &jpeg.Options{Quality: 90}); err != nil {
		panic(err)
	}
	jpg.Value = base64.StdEncoding.EncodeToString(b.Bytes())
	out = append(out, jpg)

	multi := newScene(640, 760, 0)
	multi.draw(bitmap(0), 2, 320, 70, 4*math.Pi/180, 0)
	multi.draw(bitmap(9), 3, 200, 250, 0, 0)
	multi.draw(bitmap(13), 4, 440, 450, -10*math.Pi/180, 0)
	multi.draw(bitmap(14), 2, 320, 650, 0, 0)
	all := valid(readDrawn[0].symbol, readDrawn[9].symbol, readDrawn[13].symbol, readDrawn[14].symbol)
	all.Note = "four symbols in one image, given by the top of their corners"
	all.Value = pngOf(multi.img)
	out = append(out, all)
	only := valid(readDrawn[9].symbol)
	only.Note = "the same image, only qr asked for"
	only.Symbologies = []string{"qr", "micro-qr"}
	only.Value = all.Value
	out = append(out, only)

	blank := valid()
	blank.Note = "no symbol"
	blank.Value = pngOf(newScene(320, 240, 0).img)
	out = append(out, blank)

	out = append(out, ReadCase{Note: "not an image", Value: base64.StdEncoding.EncodeToString([]byte("GIF89a, or not")), Problems: []string{"image"}, Symbols: []ReadSymbol{}})
	out = append(out, ReadCase{Note: "not base64", Value: "!!", Problems: []string{"image"}, Symbols: []ReadSymbol{}})
	return out
}
