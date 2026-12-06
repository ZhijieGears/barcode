package main

import (
	"github.com/ZhijieGears/barcode/bench/adapt/gozxing"
	"github.com/ZhijieGears/barcode/bench/footprint/measure"
)

func main() { measure.Run("QR", gozxing.PrepareMatrix, gozxing.Write) }
