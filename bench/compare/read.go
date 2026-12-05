package compare

import (
	"github.com/makiuchi-d/gozxing"
	"github.com/makiuchi-d/gozxing/aztec"
	"github.com/makiuchi-d/gozxing/datamatrix"
	mqrcode "github.com/makiuchi-d/gozxing/multi/qrcode"
	"github.com/makiuchi-d/gozxing/oned"
	"github.com/makiuchi-d/gozxing/qrcode"

	"github.com/ZhijieGears/barcode/bench/zxingcpp"
	"github.com/ZhijieGears/barcode/bench/zxingwasm"
)

// readText is a symbol a reader found: its format as the reader names it and its text.
type readText struct{ format, text string }

func readModules(out any) string {
	found, ok := out.([]readText)
	if !ok {
		return ""
	}
	texts := make([]string, len(found))
	for i, f := range found {
		texts[i] = f.text
		if (f.format == "UPC-E" || f.format == "UPC_E") && len(f.text) == 8 {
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

// gozxingRead runs every gozxing reader with TRY_HARDER and keeps the distinct texts: the multi-QR reader, and
// the Data Matrix, Aztec and linear readers, each of which finds at most one symbol (gozxing has no PDF417 reader
// and no reader of several symbols of other kinds).
func gozxingRead(in Input) func() any {
	return func() any {
		bmp, err := gozxing.NewBinaryBitmap(gozxing.NewHybridBinarizer(gozxing.NewLuminanceSourceFromImage(in.Image)))
		if err != nil {
			return nil
		}
		hints := map[gozxing.DecodeHintType]any{gozxing.DecodeHintType_TRY_HARDER: true}
		var found []readText
		add := func(r *gozxing.Result) {
			t := readText{r.GetBarcodeFormat().String(), r.GetText()}
			for _, f := range found {
				if f == t {
					return
				}
			}
			found = append(found, t)
		}
		if rs, err := mqrcode.NewQRCodeMultiReader().DecodeMultiple(bmp, hints); err == nil {
			for _, r := range rs {
				add(r)
			}
		}
		for _, r := range []gozxing.Reader{
			qrcode.NewQRCodeReader(), datamatrix.NewDataMatrixReader(), aztec.NewAztecReader(),
			oned.NewMultiFormatUPCEANReader(hints), oned.NewCode128Reader(), oned.NewCode39Reader(), oned.NewITFReader(),
		} {
			if res, err := r.Decode(bmp, hints); err == nil {
				add(res)
			}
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
