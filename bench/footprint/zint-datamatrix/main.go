package main

import (
	"github.com/ZhijieGears/barcode/bench/adapt/zint"
	"github.com/ZhijieGears/barcode/bench/footprint/measure"
)

func main() { measure.RunC("Data Matrix", zint.PrepareMatrix, zint.Run) }
