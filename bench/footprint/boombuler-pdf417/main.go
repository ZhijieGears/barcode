package main

import (
	"github.com/ZhijieGears/barcode/bench/adapt/boombuler"
	"github.com/ZhijieGears/barcode/bench/footprint/measure"
)

func main() { measure.Run("PDF417", boombuler.PrepareMatrix, boombuler.Run) }
