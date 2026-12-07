package main

import (
	"github.com/ZhijieGears/barcode/bench/adapt/zint"
	"github.com/ZhijieGears/barcode/bench/footprint/measure/cheap"
)

func main() { cheap.RunC("Aztec", zint.PrepareMatrix, zint.Run) }
