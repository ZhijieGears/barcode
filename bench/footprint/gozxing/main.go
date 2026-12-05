package main

import (
	"github.com/makiuchi-d/gozxing"
	"github.com/makiuchi-d/gozxing/oned"

	"github.com/ZhijieGears/barcode/bench/footprint/measure"
)

func main() {
	writers := map[string]gozxing.Writer{
		"code128": oned.NewCode128Writer(), "ean-13": oned.NewEAN13Writer(), "upc-a": oned.NewUPCAWriter(),
		"ean-8": oned.NewEAN8Writer(), "upc-e": oned.NewUPCEWriter(), "code39": oned.NewCode39Writer(),
		"itf": oned.NewITFWriter(),
	}
	formats := map[string]gozxing.BarcodeFormat{
		"code128": gozxing.BarcodeFormat_CODE_128, "ean-13": gozxing.BarcodeFormat_EAN_13,
		"upc-a": gozxing.BarcodeFormat_UPC_A, "ean-8": gozxing.BarcodeFormat_EAN_8, "upc-e": gozxing.BarcodeFormat_UPC_E,
		"code39": gozxing.BarcodeFormat_CODE_39, "itf": gozxing.BarcodeFormat_ITF,
	}
	hints := map[gozxing.EncodeHintType]any{gozxing.EncodeHintType_MARGIN: 0}
	measure.Run("encode-linear.json", func(v measure.Value) {
		if w, ok := writers[v.Symbology]; ok {
			_, _ = w.Encode(v.Value, formats[v.Symbology], 0, 0, hints)
		}
	})
}
