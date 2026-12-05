package ops

import (
	"slices"
	"testing"

	"github.com/ZhijieGears/barcode/gen"
)

func TestReadNamesMatchTheContract(t *testing.T) {
	all := gen.ReadSymbology("").AllValues()
	for _, s := range all {
		if readFormats.get()[s] == "" {
			t.Errorf("no zxing-cpp format to look for %s", s)
		}
	}
	for format, n := range readNames.get() {
		if !slices.Contains(all, gen.ReadSymbology(n.name)) {
			t.Errorf("%s is read as %s, which the contract does not list", format, n.name)
		}
		if n.gs1 != "" && n.name != "code128" && !slices.Contains(all, gen.ReadSymbology("gs1-"+n.name)) {
			t.Errorf("%s with GS1 data is read as gs1-%s, which the contract does not list", format, n.name)
		}
	}
}
