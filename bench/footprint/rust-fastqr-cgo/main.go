//go:build native

package main

import (
	"github.com/ZhijieGears/barcode/bench/footprint/rustfoot"
	"github.com/ZhijieGears/barcode/bench/rustcall"
)

func main() { rustfoot.Run(rustcall.LibFastQR, []uint32{rustcall.SymQR}, false) }
