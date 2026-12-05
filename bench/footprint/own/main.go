package main

import (
	"github.com/ZhijieGears/barcode/gen"
	"github.com/ZhijieGears/barcode/ops"

	"github.com/ZhijieGears/barcode/bench/footprint/measure"
)

func main() {
	measure.Run("encode-linear.json", func(v measure.Value) {
		ops.EncodeLinear(gen.EncodeLinearRequestSymbology(v.Symbology), v.Value, ops.LinearOptions{})
	})
}
