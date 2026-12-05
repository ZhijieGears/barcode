package main

import (
	qrcode "github.com/yeqown/go-qrcode/v2"

	"github.com/ZhijieGears/barcode/bench/footprint/measure"
)

type discard struct{}

func (discard) Write(qrcode.Matrix) error { return nil }

func (discard) Close() error { return nil }

func main() {
	measure.Run("encode-matrix.json", func(v measure.Value) {
		if v.Symbology == "qr" {
			if q, err := qrcode.New(v.Value); err == nil {
				_ = q.Save(discard{})
			}
		}
	})
}
