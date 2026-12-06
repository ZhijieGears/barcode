package main

import (
	"github.com/ZhijieGears/barcode/bench/adapt/skip2"
	"github.com/ZhijieGears/barcode/bench/footprint/measure"
)

func main() { measure.Run("QR", skip2.Prepare, skip2.Run) }
