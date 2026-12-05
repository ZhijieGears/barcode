package main

import (
	"github.com/boombuler/barcode/aztec"
	"github.com/boombuler/barcode/datamatrix"
	"github.com/boombuler/barcode/pdf417"
	"github.com/boombuler/barcode/qr"

	"github.com/ZhijieGears/barcode/bench/footprint/measure"
)

func main() {
	measure.Run("encode-matrix.json", func(v measure.Value) {
		switch v.Symbology {
		case "qr":
			_, _ = qr.Encode(v.Value, qr.M, qr.Auto)
		case "datamatrix":
			_, _ = datamatrix.Encode(v.Value)
		case "pdf417":
			_, _ = pdf417.Encode(v.Value, 2)
		case "aztec":
			_, _ = aztec.Encode([]byte(v.Value), 23, 0)
		}
	})
}
