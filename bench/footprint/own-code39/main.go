package main

import (
	"github.com/ZhijieGears/barcode/bench/adapt/own"
	"github.com/ZhijieGears/barcode/bench/footprint/measure"
)

func main() { measure.Run("Code 39", own.PrepareLinear, own.Linear) }
