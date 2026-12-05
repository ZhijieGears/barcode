//go:build native

package compare

import "github.com/ZhijieGears/barcode/bench/zxingcpp"

var nativeReadCandidates = []Candidate{{"zxing-cpp (cgo)", zxingCgoRead, readModules, "zxingcpp-cgo"}}

func zxingCgoRead(in Input) func() any {
	return func() any {
		rs := zxingcpp.Read(in.Image.Pix, in.Image.Rect.Dx(), in.Image.Rect.Dy())
		found := make([]readText, len(rs))
		for i, r := range rs {
			found[i] = readText{r.Format, r.Text}
		}
		return found
	}
}
