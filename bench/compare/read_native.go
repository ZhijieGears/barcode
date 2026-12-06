//go:build native

package compare

import "github.com/ZhijieGears/barcode/bench/adapt/zxingcpp"

func nativeRead(timed bool, slug string) []Candidate {
	return []Candidate{{Name: "zxing-cpp@cgo", Footprint: footprint(timed, "zxingcpp-"+slug), Prepare: zxingcpp.Prepare, Run: zxingcpp.Run}}
}
