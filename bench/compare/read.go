package compare

import (
	"strings"

	"github.com/ZhijieGears/barcode/bench/gozxingread"
	"github.com/ZhijieGears/barcode/bench/zxingcpp"
	"github.com/ZhijieGears/barcode/bench/zxingwasm"
)

type readText struct{ format, text string }

func readModules(out any) string {
	found, ok := out.([]readText)
	if !ok {
		return ""
	}
	texts := make([]string, len(found))
	for i, f := range found {
		texts[i] = f.text
		if strings.NewReplacer("-", "", "_", "", " ", "").Replace(strings.ToLower(f.format)) == "upce" && len(f.text) == 8 {
			texts[i] = upcEToGTIN13(f.text)
		}
	}
	return readWant(texts)
}

// upcEToGTIN13 expands a UPC-E number (number system, six digits, check digit) to the UPC-A number it stands for
// with a leading 0, GS1 General Specifications 24.0 figure 5.2.2.4.2-2.
func upcEToGTIN13(e string) string {
	d := e[1:7]
	var mfr, item string
	switch d[5] {
	case '0', '1', '2':
		mfr, item = d[0:2]+d[5:6]+"00", "00"+d[2:5]
	case '3':
		mfr, item = d[0:3]+"00", "000"+d[3:5]
	case '4':
		mfr, item = d[0:4]+"0", "0000"+d[4:5]
	default:
		mfr, item = d[0:5], "0000"+d[5:6]
	}
	return "0" + e[0:1] + mfr + item + e[7:8]
}

func gozxingRead(in Input) func() any {
	return func() any {
		rs := gozxingread.Read(in.Image)
		found := make([]readText, len(rs))
		for i, r := range rs {
			found[i] = readText{r.Format, r.Text}
		}
		return found
	}
}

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

func zxingWasmRead(in Input) func() any {
	if err := zxingwasm.Load(); err != nil {
		panic(err)
	}
	return func() any {
		rs, err := zxingwasm.Read(in.Image.Pix, in.Image.Rect.Dx(), in.Image.Rect.Dy())
		if err != nil {
			return nil
		}
		found := make([]readText, len(rs))
		for i, r := range rs {
			found[i] = readText{r.Format, r.Text}
		}
		return found
	}
}

var readCandidates = []Candidate{
	{"makiuchi-d/gozxing", gozxingRead, readModules, "gozxing-read"},
	{"zxing-cpp (cgo)", zxingCgoRead, readModules, "zxingcpp-cgo"},
	{"zxing-cpp (WASM)", zxingWasmRead, readModules, "zxingcpp-wasm"},
}
