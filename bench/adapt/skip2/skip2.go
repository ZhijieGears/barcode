// Package skip2 encodes the QR cases with github.com/skip2/go-qrcode v0.0.0-20200617195104-da1b6568686e.
package skip2

import (
	skip2 "github.com/skip2/go-qrcode"

	"github.com/ZhijieGears/barcode/bench/adapt/value"
)

type encode struct {
	v     string
	level skip2.RecoveryLevel
	ok    bool
}

func Prepare(c map[string]any) any {
	in := value.MatrixOf(c)
	level := map[string]skip2.RecoveryLevel{"L": skip2.Low, "M": skip2.Medium, "Q": skip2.High, "H": skip2.Highest}[in.ECC]
	return encode{in.Value, level, in.Symbology == "qr"}
}

func Run(in any) any {
	e, _ := in.(encode)
	if !e.ok {
		return nil
	}
	q, err := skip2.New(e.v, e.level)
	if err != nil {
		return nil
	}
	q.DisableBorder = true
	return q.Bitmap()
}
