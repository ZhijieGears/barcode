package main

import (
	"github.com/ZhijieGears/barcode/gen"
	"github.com/ZhijieGears/barcode/ops"

	"github.com/ZhijieGears/barcode/bench/footprint/measure"
)

func main() {
	measure.Run("encode-matrix.json", func(v measure.Value) {
		ops.EncodeMatrix(v.Value, ops.MatrixOptions{Symbology: gen.EncodeMatrixRequestSymbology(v.Symbology), Mask: -1, ECI: -1})
	})
}
