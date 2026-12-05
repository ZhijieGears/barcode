package compare

import (
	"strings"

	"github.com/boombuler/barcode"
	bcode128 "github.com/boombuler/barcode/code128"
	bcode39 "github.com/boombuler/barcode/code39"
	bean "github.com/boombuler/barcode/ean"
	btwooffive "github.com/boombuler/barcode/twooffive"
	"github.com/makiuchi-d/gozxing"
	"github.com/makiuchi-d/gozxing/oned"

	"github.com/ZhijieGears/barcode/gen"
	"github.com/ZhijieGears/barcode/ops"

	"github.com/ZhijieGears/barcode/bench/zint"
)

var linearCandidates = []Candidate{
	{Own, ownLinear, ownLinearModules, "own"},
	{"boombuler/barcode", boombulerLinear, boombulerModules, "boombuler"},
	{"makiuchi-d/gozxing", gozxingLinear, gozxingModules, "gozxing"},
	{"Zint@cgo", zintLinear, zintModules, "zint"},
}

func ownLinear(in Input) func() any {
	sym := gen.EncodeLinearRequestSymbology(in.Symbology)
	o := ops.LinearOptions{AddCheck: in.AddCheck}
	return func() any {
		l, p := ops.EncodeLinear(sym, in.Value, o)
		if p != "" {
			return nil
		}
		return l
	}
}

func ownLinearModules(out any) string {
	l, ok := out.(*ops.Linear)
	if !ok {
		return ""
	}
	b := make([]byte, len(l.Bars))
	for i, v := range l.Bars {
		b[i] = '0' + v
	}
	return string(b)
}

// boombuler/barcode v1.1.1 and gozxing v0.1.2-0.20250720151325-95e256b768ac take U+00F1 for FNC1 in Code 128.
func gs1Escaped(v string) string {
	l, p := ops.EncodeLinear(gen.EncodeLinearRequestSymbologyGs1128, v, ops.LinearOptions{})
	if p != "" {
		return v
	}
	return "ñ" + strings.ReplaceAll(l.Data, "\x1d", "ñ")
}

func boombulerLinear(in Input) func() any {
	v := in.Value
	var f func() (barcode.Barcode, error)
	switch in.Symbology {
	case "code128":
		f = func() (barcode.Barcode, error) { return bcode128.Encode(v) }
	case "gs1-128":
		v = gs1Escaped(v)
		f = func() (barcode.Barcode, error) { return bcode128.Encode(v) }
	case "ean-13", "ean-8":
		f = func() (barcode.Barcode, error) { return bean.Encode(v) }
	case "upc-a":
		v = "0" + v
		f = func() (barcode.Barcode, error) { return bean.Encode(v) }
	case "code39", "code39-full-ascii":
		full := in.Symbology == "code39-full-ascii"
		f = func() (barcode.Barcode, error) { return bcode39.Encode(v, in.AddCheck, full) }
	case "itf", "itf-14":
		check := in.AddCheck || (in.Symbology == "itf-14" && len(v) == 13)
		f = func() (barcode.Barcode, error) {
			s := v
			if check {
				var err error
				if s, err = btwooffive.AddCheckSum(s); err != nil {
					return nil, err
				}
			}
			return btwooffive.Encode(s, true)
		}
	default:
		return func() any { return nil }
	}
	return func() any {
		b, err := f()
		if err != nil {
			return nil
		}
		return b
	}
}

func boombulerModules(out any) string {
	b, ok := out.(barcode.Barcode)
	if !ok {
		return ""
	}
	r := b.Bounds()
	s := make([]byte, r.Dx())
	for x := range s {
		s[x] = '0'
		if c, _, _, _ := b.At(r.Min.X+x, r.Min.Y).RGBA(); c < 0x8000 {
			s[x] = '1'
		}
	}
	return string(s)
}

func gozxingLinear(in Input) func() any {
	v := in.Value
	var w gozxing.Writer
	var format gozxing.BarcodeFormat
	switch in.Symbology {
	case "code128":
		w, format = oned.NewCode128Writer(), gozxing.BarcodeFormat_CODE_128
	case "gs1-128":
		v = gs1Escaped(v)
		w, format = oned.NewCode128Writer(), gozxing.BarcodeFormat_CODE_128
	case "ean-13":
		w, format = oned.NewEAN13Writer(), gozxing.BarcodeFormat_EAN_13
	case "upc-a":
		w, format = oned.NewUPCAWriter(), gozxing.BarcodeFormat_UPC_A
	case "ean-8":
		w, format = oned.NewEAN8Writer(), gozxing.BarcodeFormat_EAN_8
	case "upc-e":
		if len(v) == 6 {
			v = "0" + v
		}
		w, format = oned.NewUPCEWriter(), gozxing.BarcodeFormat_UPC_E
	case "code39", "code39-full-ascii":
		w, format = oned.NewCode39Writer(), gozxing.BarcodeFormat_CODE_39
	default:
		w, format = oned.NewITFWriter(), gozxing.BarcodeFormat_ITF
	}
	hints := map[gozxing.EncodeHintType]any{gozxing.EncodeHintType_MARGIN: 0}
	return func() any {
		m, err := w.Encode(v, format, 0, 0, hints)
		if err != nil {
			return nil
		}
		return m
	}
}

func gozxingModules(out any) string {
	m, ok := out.(*gozxing.BitMatrix)
	if !ok {
		return ""
	}
	s := make([]byte, m.GetWidth())
	for x := range s {
		s[x] = '0'
		if m.Get(x, 0) {
			s[x] = '1'
		}
	}
	return string(s)
}

var zintSymbol = zint.New()

func zintLinear(in Input) func() any {
	v := in.Value
	o := zint.Options{InputMode: zint.UnicodeMode}
	switch in.Symbology {
	case "code128":
		o.Symbology = zint.Code128
	case "gs1-128":
		o.Symbology, o.InputMode = zint.GS1128, zint.GS1Mode
		v = strings.NewReplacer("(", "[", ")", "]", `\(`, "(").Replace(v)
	case "ean-13":
		o.Symbology = zint.EAN13
	case "upc-a":
		o.Symbology = zint.UPCA
	case "ean-8":
		o.Symbology = zint.EAN8
	case "upc-e":
		o.Symbology = zint.UPCE
	case "code39":
		o.Symbology = zint.Code39
	case "code39-full-ascii":
		o.Symbology = zint.ExCode39
	case "itf":
		o.Symbology = zint.C25Inter
	default:
		o.Symbology = zint.ITF14
	}
	if in.AddCheck {
		o.Option2 = 1
	}
	data := []byte(v)
	return func() any {
		rows, err := zintSymbol.Encode(o, data)
		if err != nil {
			return nil
		}
		return rows
	}
}

func zintModules(out any) string {
	rows, ok := out.([][]byte)
	if !ok || len(rows) == 0 {
		return ""
	}
	s := make([]byte, len(rows[0]))
	for i, v := range rows[0] {
		s[i] = '0' + v
	}
	return string(s)
}
