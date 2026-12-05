// Package gozxingread runs every reader of gozxing v0.1.2-0.20250720151325-95e256b768ac
// (https://github.com/makiuchi-d/gozxing) on an image: the multi-QR reader, and the Data Matrix, Aztec and linear
// readers, each of which finds at most one symbol (gozxing has no PDF417 reader and no reader of several symbols
// of other kinds).
package gozxingread

import (
	"image"

	"github.com/makiuchi-d/gozxing"
	"github.com/makiuchi-d/gozxing/aztec"
	"github.com/makiuchi-d/gozxing/datamatrix"
	mqrcode "github.com/makiuchi-d/gozxing/multi/qrcode"
	"github.com/makiuchi-d/gozxing/oned"
	"github.com/makiuchi-d/gozxing/qrcode"
)

type Result struct{ Format, Text string }

func Read(img image.Image) []Result {
	bmp, err := gozxing.NewBinaryBitmap(gozxing.NewHybridBinarizer(gozxing.NewLuminanceSourceFromImage(img)))
	if err != nil {
		return nil
	}
	hints := map[gozxing.DecodeHintType]any{gozxing.DecodeHintType_TRY_HARDER: true}
	var found []Result
	add := func(r *gozxing.Result) {
		t := Result{r.GetBarcodeFormat().String(), r.GetText()}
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
