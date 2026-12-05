package main

import (
	"github.com/makiuchi-d/gozxing"
	"github.com/makiuchi-d/gozxing/datamatrix"
	"github.com/makiuchi-d/gozxing/qrcode"

	"github.com/ZhijieGears/barcode/bench/footprint/measure"
)

func main() {
	qr, dm := qrcode.NewQRCodeWriter(), datamatrix.NewDataMatrixWriter()
	hints := map[gozxing.EncodeHintType]any{gozxing.EncodeHintType_MARGIN: 0}
	measure.Run("encode-matrix.json", func(v measure.Value) {
		switch v.Symbology {
		case "qr":
			_, _ = qr.Encode(v.Value, gozxing.BarcodeFormat_QR_CODE, 0, 0, hints)
		case "datamatrix":
			_, _ = dm.Encode(v.Value, gozxing.BarcodeFormat_DATA_MATRIX, 0, 0, hints)
		}
	})
}
