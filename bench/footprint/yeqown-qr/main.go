package main

import (
	"github.com/ZhijieGears/barcode/bench/adapt/yeqown"
	"github.com/ZhijieGears/barcode/bench/footprint/measure"
)

func main() { measure.Run("QR", yeqown.Prepare, yeqown.Run) }
