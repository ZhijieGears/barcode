package main

import (
	"github.com/ZhijieGears/barcode/bench/adapt/own"
	"github.com/ZhijieGears/barcode/bench/footprint/measure"
)

func main() { measure.Run("Aztec", own.PrepareMatrix, own.Matrix) }
