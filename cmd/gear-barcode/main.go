package main

import (
	"os"

	gearkit "github.com/ZhijieGears/gearkit/go"

	"github.com/ZhijieGears/barcode"
)

var version = "dev"

func main() {
	os.Exit(gearkit.Main(gearkit.Gear{
		Name: "barcode", Version: version, Manifest: barcode.Manifest, Open: barcode.Open,
	}, os.Args[1:], os.Stdout, os.Stderr))
}
