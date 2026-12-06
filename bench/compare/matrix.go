package compare

import (
	"image"
	"image/color"
	"strings"
	"unicode/utf8"

	"github.com/makiuchi-d/gozxing"
	"github.com/makiuchi-d/gozxing/aztec"
	"github.com/makiuchi-d/gozxing/datamatrix"
	"github.com/makiuchi-d/gozxing/qrcode"
)

func gridImage(modules string) image.Image {
	const px, qz = 3, 4
	rows := strings.Split(modules, "\n")
	img := image.NewGray(image.Rect(0, 0, (len(rows[0])+2*qz)*px, (len(rows)+2*qz)*px))
	for i := range img.Pix {
		img.Pix[i] = 255
	}
	for y, r := range rows {
		for x, m := range r {
			if m != '1' {
				continue
			}
			for dy := range px {
				for dx := range px {
					img.SetGray((x+qz)*px+dx, (y+qz)*px+dy, color.Gray{})
				}
			}
		}
	}
	return img
}

func decodeMatrix(sym, modules string) string {
	if modules == "" {
		return ""
	}
	if sym == "pdf417" {
		return decodePDF417(strings.Split(modules, "\n"))
	}
	bmp, err := gozxing.NewBinaryBitmapFromImage(gridImage(modules))
	if err != nil {
		return ""
	}
	var r gozxing.Reader
	switch sym {
	case "qr", "gs1-qr":
		r = qrcode.NewQRCodeReader()
	case "datamatrix", "gs1-datamatrix":
		r = datamatrix.NewDataMatrixReader()
	default:
		r = aztec.NewAztecReader()
	}
	res, err := r.Decode(bmp, map[gozxing.DecodeHintType]any{gozxing.DecodeHintType_PURE_BARCODE: true})
	if err != nil {
		return ""
	}
	text := res.GetText()
	if strings.HasPrefix(sym, "gs1-") {
		// gozxing v0.1.2-0.20250720151325-95e256b768ac gives FNC1 in the first position of Data Matrix and Aztec as GS.
		text = strings.TrimPrefix(text, "\x1d")
	}
	if rest, ok := strings.CutPrefix(text, "\x1a"); ok && strings.HasPrefix(sym, "datamatrix") {
		// The same gozxing reads Data Matrix's ECI 26 as the character U+001A and the UTF-8 bytes after it as
		// ISO/IEC 8859-1 characters.
		b := make([]byte, 0, len(rest))
		for _, r := range rest {
			b = append(b, byte(r))
		}
		text = string(b)
	}
	if !utf8.ValidString(text) {
		return ""
	}
	return text
}
