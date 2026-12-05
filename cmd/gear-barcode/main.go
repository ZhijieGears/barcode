package main

import (
	"fmt"
	"os"

	gearkit "github.com/ZhijieGears/gearkit/go"

	"github.com/ZhijieGears/barcode"
)

var version = "dev"

func main() {
	c, err := barcode.ConfigFromEnv()
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	h, err := barcode.Handler(barcode.New(c))
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	os.Exit(gearkit.Main(gearkit.Gear{
		Name: "barcode", Version: version, Manifest: barcode.Manifest, Handler: h,
	}, os.Args[1:], os.Stdout, os.Stderr))
}
