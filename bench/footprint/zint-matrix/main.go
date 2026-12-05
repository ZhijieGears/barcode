package main

import (
	"github.com/ZhijieGears/barcode/bench/footprint/measure"
	"github.com/ZhijieGears/barcode/bench/zint"
)

func main() {
	syms := map[string]int{
		"qr": zint.QRCode, "datamatrix": zint.DataMatrix, "pdf417": zint.PDF417, "aztec": zint.Aztec, "hanxin": zint.HanXin,
	}
	s := zint.New()
	measure.RunC("encode-matrix.json", func(v measure.Value) {
		if sym, ok := syms[v.Symbology]; ok && v.Value != "" {
			_, _ = s.Encode(zint.Options{Symbology: sym, InputMode: zint.UnicodeMode}, []byte(v.Value))
		}
	})
}
