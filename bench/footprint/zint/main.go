package main

import (
	"github.com/ZhijieGears/barcode/bench/footprint/measure"
	"github.com/ZhijieGears/barcode/bench/zint"
)

func main() {
	syms := map[string]int{
		"code128": zint.Code128, "ean-13": zint.EAN13, "upc-a": zint.UPCA, "ean-8": zint.EAN8, "upc-e": zint.UPCE,
		"code39": zint.Code39, "code39-full-ascii": zint.ExCode39, "itf": zint.C25Inter, "itf-14": zint.ITF14,
	}
	s := zint.New()
	measure.RunC("encode-linear.json", func(v measure.Value) {
		if sym, ok := syms[v.Symbology]; ok && v.Value != "" {
			_, _ = s.Encode(zint.Options{Symbology: sym, InputMode: zint.UnicodeMode}, []byte(v.Value))
		}
	})
}
