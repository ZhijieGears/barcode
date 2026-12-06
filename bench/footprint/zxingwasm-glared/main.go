package main

import (
	"github.com/ZhijieGears/barcode/bench/adapt/zxingwasm"
	"github.com/ZhijieGears/barcode/bench/footprint/measure"
)

func main() { measure.Run("反光", zxingwasm.Prepare, zxingwasm.Run) }
