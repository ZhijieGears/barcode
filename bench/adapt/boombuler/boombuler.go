// Package boombuler encodes the cases with github.com/boombuler/barcode v1.1.1.
package boombuler

import (
	"strings"

	"github.com/boombuler/barcode"
	baztec "github.com/boombuler/barcode/aztec"
	bcode128 "github.com/boombuler/barcode/code128"
	bcode39 "github.com/boombuler/barcode/code39"
	bdatamatrix "github.com/boombuler/barcode/datamatrix"
	bean "github.com/boombuler/barcode/ean"
	bpdf417 "github.com/boombuler/barcode/pdf417"
	bqr "github.com/boombuler/barcode/qr"
	btwooffive "github.com/boombuler/barcode/twooffive"

	"github.com/ZhijieGears/barcode/gen"
	"github.com/ZhijieGears/barcode/ops"

	"github.com/ZhijieGears/barcode/bench/adapt/value"
)

type encode func() (barcode.Barcode, error)

// GS1Escaped writes GS1 data for boombuler/barcode v1.1.1 and gozxing v0.1.2-0.20250720151325-95e256b768ac, which
// take U+00F1 for FNC1 in Code 128.
func GS1Escaped(v string) string {
	l, p := ops.EncodeLinear(gen.EncodeLinearRequestSymbologyGs1128, v, ops.LinearOptions{})
	if p != "" {
		return v
	}
	return "ñ" + strings.ReplaceAll(l.Data, "\x1d", "ñ")
}

func PrepareLinear(c map[string]any) any {
	in := value.LinearOf(c)
	v := in.Value
	switch in.Symbology {
	case "code128":
		return encode(func() (barcode.Barcode, error) { return bcode128.Encode(v) })
	case "gs1-128":
		v = GS1Escaped(v)
		return encode(func() (barcode.Barcode, error) { return bcode128.Encode(v) })
	case "ean-13", "ean-8":
		return encode(func() (barcode.Barcode, error) { return bean.Encode(v) })
	case "upc-a":
		v = "0" + v
		return encode(func() (barcode.Barcode, error) { return bean.Encode(v) })
	case "code39", "code39-full-ascii":
		full := in.Symbology == "code39-full-ascii"
		return encode(func() (barcode.Barcode, error) { return bcode39.Encode(v, in.AddCheck, full) })
	case "itf", "itf-14":
		check := in.AddCheck || (in.Symbology == "itf-14" && len(v) == 13)
		return encode(func() (barcode.Barcode, error) {
			s := v
			if check {
				var err error
				if s, err = btwooffive.AddCheckSum(s); err != nil {
					return nil, err
				}
			}
			return btwooffive.Encode(s, true)
		})
	}
	return encode(nil)
}

func PrepareMatrix(c map[string]any) any {
	in := value.MatrixOf(c)
	v := in.Value
	switch in.Symbology {
	case "qr":
		level := map[string]bqr.ErrorCorrectionLevel{"L": bqr.L, "M": bqr.M, "Q": bqr.Q, "H": bqr.H}[in.ECC]
		return encode(func() (barcode.Barcode, error) { return bqr.Encode(v, level, bqr.Auto) })
	case "datamatrix":
		return encode(func() (barcode.Barcode, error) { return bdatamatrix.Encode(v) })
	case "pdf417":
		level := in.ECC[0] - '0'
		return encode(func() (barcode.Barcode, error) { return bpdf417.Encode(v, level) })
	case "aztec":
		percent := map[string]int{"23": 23, "50": 50}[in.ECC]
		return encode(func() (barcode.Barcode, error) { return baztec.Encode([]byte(v), percent, 0) })
	}
	return encode(nil)
}

func Run(in any) any {
	f, _ := in.(encode)
	if f == nil {
		return nil
	}
	b, err := f()
	if err != nil {
		return nil
	}
	return b
}
