// Package yeqown encodes the QR cases with github.com/yeqown/go-qrcode/v2 v2.3.0.
package yeqown

import (
	yeqown "github.com/yeqown/go-qrcode/v2"

	"github.com/ZhijieGears/barcode/bench/adapt/value"
)

type encode struct {
	v     string
	level yeqown.EncodeOption
	ok    bool
}

func Prepare(c map[string]any) any {
	in := value.MatrixOf(c)
	level := map[string]yeqown.EncodeOption{
		"L": yeqown.WithErrorCorrectionLevel(yeqown.ErrorCorrectionLow),
		"M": yeqown.WithErrorCorrectionLevel(yeqown.ErrorCorrectionMedium),
		"Q": yeqown.WithErrorCorrectionLevel(yeqown.ErrorCorrectionQuart),
		"H": yeqown.WithErrorCorrectionLevel(yeqown.ErrorCorrectionHighest),
	}[in.ECC]
	return encode{in.Value, level, in.Symbology == "qr"}
}

type capture struct{ bitmap [][]bool }

func (c *capture) Write(m yeqown.Matrix) error {
	c.bitmap = m.Bitmap()
	return nil
}

func (c *capture) Close() error { return nil }

func Run(in any) any {
	e, _ := in.(encode)
	if !e.ok {
		return nil
	}
	q, err := yeqown.NewWith(e.v, e.level)
	if err != nil {
		return nil
	}
	c := &capture{}
	if err := q.Save(c); err != nil {
		return nil
	}
	return c.bitmap
}
