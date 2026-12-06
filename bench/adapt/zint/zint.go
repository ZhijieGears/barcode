// Package zint encodes the cases with Zint 2.16.0 through cgo (bench/zint).
package zint

import (
	"strings"
	"sync"

	"github.com/ZhijieGears/barcode/bench/adapt/value"
	"github.com/ZhijieGears/barcode/bench/zint"
)

type encode struct {
	o    zint.Options
	data []byte
}

// The symbol is made on first use, not at package initialization, so that a footprint program measures it.
var symbol = sync.OnceValue(zint.New)

func PrepareLinear(c map[string]any) any {
	in := value.LinearOf(c)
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
	return encode{o, []byte(v)}
}

func latin1(v string) bool {
	for _, r := range v {
		if r > 0xff {
			return false
		}
	}
	return true
}

// PrepareMatrix asks for ECI 26 (UTF-8) when the value is not all ISO/IEC 8859-1, ECI 32 (GB 18030) for Han Xin
// Code, as the Gear does (README).
func PrepareMatrix(c map[string]any) any {
	in := value.MatrixOf(c)
	o := zint.Options{InputMode: zint.UnicodeMode}
	v := in.Value
	switch in.Symbology {
	case "qr", "gs1-qr":
		o.Symbology, o.Option1 = zint.QRCode, strings.Index("LMQH", in.ECC)+1
	case "datamatrix", "gs1-datamatrix":
		o.Symbology, o.Option3 = zint.DataMatrix, zint.DMSquare
	case "pdf417":
		o.Symbology, o.Option1 = zint.PDF417, int(in.ECC[0]-'0')
	case "aztec", "gs1-aztec":
		o.Symbology, o.Option1 = zint.Aztec, map[string]int{"10": 1, "23": 2, "36": 3, "50": 4}[in.ECC]
	case "hanxin":
		o.Symbology, o.Option1 = zint.HanXin, int(in.ECC[1]-'0')
	}
	switch {
	case strings.HasPrefix(in.Symbology, "gs1-"):
		o.InputMode = zint.GS1Mode
		v = strings.NewReplacer("(", "[", ")", "]").Replace(v)
	case !latin1(v) && in.Symbology == "hanxin":
		o.ECI = 32
	case !latin1(v):
		o.ECI = 26
	}
	return encode{o, []byte(v)}
}

func Run(in any) any {
	e, _ := in.(encode)
	rows, err := symbol().Encode(e.o, e.data)
	if err != nil {
		return nil
	}
	return rows
}
