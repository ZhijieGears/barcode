package main

import (
	"github.com/boombuler/barcode/code128"
	"github.com/boombuler/barcode/code39"
	"github.com/boombuler/barcode/ean"
	"github.com/boombuler/barcode/twooffive"

	"github.com/ZhijieGears/barcode/bench/footprint/measure"
)

func main() {
	measure.Run("encode-linear.json", func(v measure.Value) {
		switch v.Symbology {
		case "code128", "gs1-128":
			_, _ = code128.Encode(v.Value)
		case "ean-13", "ean-8", "upc-a":
			_, _ = ean.Encode(v.Value)
		case "code39", "code39-full-ascii":
			_, _ = code39.Encode(v.Value, false, true)
		case "itf", "itf-14":
			_, _ = twooffive.Encode(v.Value, true)
		}
	})
}
