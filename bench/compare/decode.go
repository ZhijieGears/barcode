package compare

import (
	"image"
	"image/color"
	"strings"
	"unicode/utf8"

	"github.com/makiuchi-d/gozxing"
	"github.com/makiuchi-d/gozxing/oned"
)

func moduleImage(modules string) image.Image {
	const px, qz = 2, 12
	img := image.NewGray(image.Rect(0, 0, (len(modules)+2*qz)*px, 30))
	for i := range img.Pix {
		img.Pix[i] = 255
	}
	for x, m := range modules {
		if m == '1' {
			for y := range 30 {
				for k := range px {
					img.SetGray((x+qz)*px+k, y, color.Gray{})
				}
			}
		}
	}
	return img
}

func decodeLinear(sym, modules string) string {
	if modules == "" {
		return ""
	}
	bmp, err := gozxing.NewBinaryBitmapFromImage(moduleImage(modules))
	if err != nil {
		return ""
	}
	hints := map[gozxing.DecodeHintType]any{gozxing.DecodeHintType_PURE_BARCODE: true}
	var r gozxing.Reader
	switch sym {
	case "code128":
		r = oned.NewCode128Reader()
	case "gs1-128":
		r = oned.NewCode128Reader()
		hints[gozxing.DecodeHintType_ASSUME_GS1] = true
	case "ean-13":
		r = oned.NewEAN13Reader()
	case "upc-a":
		r = oned.NewUPCAReader()
	case "ean-8":
		r = oned.NewEAN8Reader()
	case "upc-e":
		r = oned.NewUPCEReader()
	case "code39":
		r = oned.NewCode39Reader()
	case "code39-full-ascii":
		r = oned.NewCode39ReaderWithFlags(false, true)
	default:
		r = oned.NewITFReader()
		hints[gozxing.DecodeHintType_ALLOWED_LENGTHS] = []int{6, 8, 10, 12, 14, 16, 18, 20}
	}
	res, err := r.Decode(bmp, hints)
	if err != nil {
		return ""
	}
	text := res.GetText()
	if !utf8.ValidString(text) {
		// gozxing v0.1.2-0.20250720151325-95e256b768ac gives the bytes of Code 128's ISO/IEC 8859-1 characters as they are.
		r := make([]rune, len(text))
		for i := range len(text) {
			r[i] = rune(text[i])
		}
		text = string(r)
	}
	if sym == "gs1-128" {
		t, ok := strings.CutPrefix(text, "]C1")
		if !ok {
			return ""
		}
		text = t
	}
	if ext, ok := res.GetResultMetadata()[gozxing.ResultMetadataType_UPC_EAN_EXTENSION].(string); ok {
		text += "+" + ext
	}
	return text
}
