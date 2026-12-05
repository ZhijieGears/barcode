package ops

import (
	"bytes"
	"cmp"
	"encoding/base64"
	"image"
	"image/color"
	"slices"
	"strings"

	"github.com/ZhijieGears/barcode/gen"
	"github.com/ZhijieGears/barcode/zxing"
)

// MaxReadPixels keeps an image within 32 MiB of grey in the reader's memory; ImageView of zxing-cpp 3.2.1 takes
// at most 65535 pixels a side.
const (
	MaxReadPixels = 32 << 20
	maxReadSide   = 65535
)

func Grey(b64 string) (*image.Gray, gen.ValueProblem) {
	raw, err := base64.StdEncoding.DecodeString(b64)
	if err != nil {
		return nil, ProblemImage
	}
	cfg, _, err := image.DecodeConfig(bytes.NewReader(raw))
	if err != nil {
		return nil, ProblemImage
	}
	if cfg.Width == 0 || cfg.Height == 0 {
		return nil, ProblemImage
	}
	if cfg.Width > maxReadSide || cfg.Height > maxReadSide || cfg.Width*cfg.Height > MaxReadPixels {
		return nil, ProblemPixels
	}
	img, _, err := image.Decode(bytes.NewReader(raw))
	if err != nil {
		return nil, ProblemImage
	}
	return grey(img), ""
}

// lum is RGBToLum of zxing-cpp 3.2.1 core/src/ImageView.h, the conversion its reader applies to colour images.
func lum(r, g, b uint32) uint8 { return uint8((306*r + 601*g + 117*b + 0x200) >> 10) } //nolint:gosec // at most 255 for r, g, b up to 255

func grey(img image.Image) *image.Gray {
	b := img.Bounds()
	out := image.NewGray(image.Rect(0, 0, b.Dx(), b.Dy()))
	w := b.Dx()
	switch m := img.(type) {
	case *image.Gray:
		for y := range b.Dy() {
			copy(out.Pix[y*w:(y+1)*w], m.Pix[m.PixOffset(b.Min.X, b.Min.Y+y):])
		}
	case *image.YCbCr:
		for y := range b.Dy() {
			copy(out.Pix[y*w:(y+1)*w], m.Y[m.YOffset(b.Min.X, b.Min.Y+y):])
		}
	case *image.NRGBA:
		for y := range b.Dy() {
			row, dst := m.Pix[m.PixOffset(b.Min.X, b.Min.Y+y):], out.Pix[y*w:(y+1)*w]
			for x := range dst {
				p := row[4*x : 4*x+4 : 4*x+4]
				l, a := uint32(lum(uint32(p[0]), uint32(p[1]), uint32(p[2]))), uint32(p[3])
				dst[x] = uint8((l*a + 255*(255-a) + 127) / 255) //nolint:gosec // a mean of l and 255 weighted by a
			}
		}
	default:
		for y := range b.Dy() {
			dst := out.Pix[y*w : (y+1)*w]
			for x := range dst {
				c, _ := color.NRGBAModel.Convert(img.At(b.Min.X+x, b.Min.Y+y)).(color.NRGBA)
				l, a := uint32(lum(uint32(c.R), uint32(c.G), uint32(c.B))), uint32(c.A)
				dst[x] = uint8((l*a + 255*(255-a) + 127) / 255) //nolint:gosec // a mean of l and 255 weighted by a
			}
		}
	}
	return out
}

// readNames maps the BarcodeFormat enum names zxing-cpp 3.2.1 reports (core/src/BarcodeFormat.h) to the
// symbology names of the contract; gs1 marks those that become gs1-<name> with the symbology identifier of GS1
// data (ISO/IEC 15424: ]C1, ]Q3, ]d2, ]z1 FNC1 in the first position).
type readName struct{ name, gs1 string }

var readNames = lazy[map[string]readName]{build: func() map[string]readName {
	return map[string]readName{
		"Codabar": {name: "codabar"}, "Code39": {name: "code39"}, "Code39Std": {name: "code39"},
		"Code39Ext": {name: "code39-full-ascii"}, "Code32": {name: "code32"}, "PZN": {name: "pzn"},
		"Code93": {name: "code93"}, "Code128": {"code128", "]C1"}, "ITF": {name: "itf"}, "ITF14": {name: "itf"},
		"DataBar": {name: "databar"}, "DataBarOmni": {name: "databar"}, "DataBarStk": {name: "databar"},
		"DataBarStkOmni": {name: "databar"}, "DataBarLtd": {name: "databar-limited"},
		"DataBarExp": {name: "databar-expanded"}, "DataBarExpStk": {name: "databar-expanded"},
		"EAN13": {name: "ean-13"}, "ISBN": {name: "ean-13"}, "EAN8": {name: "ean-8"}, "UPCA": {name: "upc-a"},
		"UPCE": {name: "upc-e"}, "Telepen": {name: "telepen"}, "TelepenAlpha": {name: "telepen"},
		"TelepenNumeric": {name: "telepen"}, "DXFilmEdge": {name: "dx-film-edge"},
		"PDF417": {name: "pdf417"}, "CompactPDF417": {name: "pdf417"}, "MicroPDF417": {name: "micropdf417"},
		"Aztec": {"aztec", "]z1"}, "AztecCode": {"aztec", "]z1"}, "AztecRune": {name: "aztec-rune"},
		"QRCode": {"qr", "]Q3"}, "QRCodeModel1": {name: "qr"}, "QRCodeModel2": {"qr", "]Q3"},
		"MicroQRCode": {name: "micro-qr"}, "RMQRCode": {name: "rmqr"},
		"DataMatrix": {"datamatrix", "]d2"}, "MaxiCode": {name: "maxicode"},
	}
}}

var readFormats = lazy[map[gen.ReadSymbology]string]{build: func() map[gen.ReadSymbology]string {
	return map[gen.ReadSymbology]string{
		"codabar": "Codabar", "code39": "Code39", "code39-full-ascii": "Code39", "code32": "Code39", "pzn": "Code39",
		"code93": "Code93", "code128": "Code128", "gs1-128": "Code128", "itf": "ITF",
		"databar": "DataBar", "databar-limited": "DataBar", "databar-expanded": "DataBar",
		"ean-13": "EAN13,ISBN", "ean-8": "EAN8", "upc-a": "UPCA", "upc-e": "UPCE", "telepen": "Telepen",
		"dx-film-edge": "DXFilmEdge", "pdf417": "PDF417", "micropdf417": "PDF417", "aztec": "Aztec",
		"gs1-aztec": "Aztec", "aztec-rune": "Aztec", "qr": "QRCode", "gs1-qr": "QRCode", "micro-qr": "QRCode",
		"rmqr": "QRCode", "datamatrix": "DataMatrix", "gs1-datamatrix": "DataMatrix", "maxicode": "MaxiCode",
	}
}}

func ReadFormats(want []gen.ReadSymbology) string {
	var f []string
	for _, s := range want {
		for _, name := range strings.Split(readFormats.get()[s], ",") {
			if !slices.Contains(f, name) {
				f = append(f, name)
			}
		}
	}
	slices.Sort(f)
	return strings.Join(f, ",")
}

func symbologyOf(s zxing.Symbol) string {
	n, ok := readNames.get()[s.Format]
	if !ok {
		return strings.ToLower(s.Format)
	}
	if n.gs1 != "" && s.Identifier == n.gs1 {
		if n.name == "code128" {
			return "gs1-128"
		}
		return "gs1-" + n.name
	}
	return n.name
}

func ReadResult(found []zxing.Symbol, want []gen.ReadSymbology) gen.ReadResult {
	out := gen.ReadResult{Valid: true, Problems: []gen.ValueProblem{}, Symbols: []gen.ReadSymbol{}}
	for _, s := range found {
		sym := symbologyOf(s)
		if len(want) > 0 && !slices.Contains(want, gen.ReadSymbology(sym)) {
			continue
		}
		rs := gen.ReadSymbol{Symbology: sym, Text: s.Text, Identifier: s.Identifier}
		for _, p := range s.Position {
			rs.Position = append(rs.Position, gen.Point{X: p.X, Y: p.Y})
		}
		out.Symbols = append(out.Symbols, rs)
	}
	slices.SortStableFunc(out.Symbols, func(a, b gen.ReadSymbol) int {
		ay, ax := corner(a.Position)
		by, bx := corner(b.Position)
		return cmp.Or(cmp.Compare(ay, by), cmp.Compare(ax, bx))
	})
	return out
}

func corner(ps []gen.Point) (top, left int) {
	top, left = ps[0].Y, ps[0].X
	for _, p := range ps[1:] {
		top, left = min(top, p.Y), min(left, p.X)
	}
	return top, left
}

func ReadProblem(p gen.ValueProblem) gen.ReadResult {
	return gen.ReadResult{Valid: false, Problems: []gen.ValueProblem{p}, Symbols: []gen.ReadSymbol{}}
}
