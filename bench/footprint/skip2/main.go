package main

import (
	qrcode "github.com/skip2/go-qrcode"

	"github.com/ZhijieGears/barcode/bench/footprint/measure"
)

func main() {
	measure.Run("encode-matrix.json", func(v measure.Value) {
		if v.Symbology == "qr" {
			if q, err := qrcode.New(v.Value, qrcode.Medium); err == nil {
				_ = q.Bitmap()
			}
		}
	})
}
