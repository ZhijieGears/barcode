// Package gozxing writes and reads the cases with github.com/makiuchi-d/gozxing v0.1.2-0.20250720151325-95e256b768ac.
// Reading runs every reader it has: the multi-QR reader, and the Data Matrix, Aztec and linear readers, each of which
// finds at most one symbol (gozxing has no PDF417 reader and no reader of several symbols of other kinds).
package gozxing

import (
	"image"
	"strings"

	"github.com/makiuchi-d/gozxing"
	"github.com/makiuchi-d/gozxing/aztec"
	"github.com/makiuchi-d/gozxing/datamatrix"
	mqrcode "github.com/makiuchi-d/gozxing/multi/qrcode"
	"github.com/makiuchi-d/gozxing/oned"
	"github.com/makiuchi-d/gozxing/qrcode"

	"github.com/ZhijieGears/barcode/tests/make/gs1"

	"github.com/ZhijieGears/barcode/bench/adapt/boombuler"
	"github.com/ZhijieGears/barcode/bench/adapt/value"
)

type write struct {
	w      gozxing.Writer
	format gozxing.BarcodeFormat
	v      string
	hints  map[gozxing.EncodeHintType]any
}

func PrepareLinear(c map[string]any) any {
	in := value.LinearOf(c)
	v := in.Value
	var w gozxing.Writer
	var format gozxing.BarcodeFormat
	switch in.Symbology {
	case "code128":
		w, format = oned.NewCode128Writer(), gozxing.BarcodeFormat_CODE_128
	case "gs1-128":
		v = boombuler.GS1Escaped(v)
		w, format = oned.NewCode128Writer(), gozxing.BarcodeFormat_CODE_128
	case "ean-13":
		w, format = oned.NewEAN13Writer(), gozxing.BarcodeFormat_EAN_13
	case "upc-a":
		w, format = oned.NewUPCAWriter(), gozxing.BarcodeFormat_UPC_A
	case "ean-8":
		w, format = oned.NewEAN8Writer(), gozxing.BarcodeFormat_EAN_8
	case "upc-e":
		if len(v) == 6 {
			v = "0" + v
		}
		w, format = oned.NewUPCEWriter(), gozxing.BarcodeFormat_UPC_E
	case "code39", "code39-full-ascii":
		if in.AddCheck {
			v += value.Mod43(v)
		}
		w, format = oned.NewCode39Writer(), gozxing.BarcodeFormat_CODE_39
	default:
		if in.AddCheck || (in.Symbology == "itf-14" && len(v) == 13) {
			v += value.Mod10(v)
		}
		w, format = oned.NewITFWriter(), gozxing.BarcodeFormat_ITF
	}
	return write{w, format, v, map[gozxing.EncodeHintType]any{gozxing.EncodeHintType_MARGIN: 0}}
}

func PrepareMatrix(c map[string]any) any {
	in := value.MatrixOf(c)
	hints := map[gozxing.EncodeHintType]any{gozxing.EncodeHintType_MARGIN: 0}
	var w gozxing.Writer
	var format gozxing.BarcodeFormat
	v := in.Value
	switch in.Symbology {
	case "qr", "gs1-qr":
		w, format = qrcode.NewQRCodeWriter(), gozxing.BarcodeFormat_QR_CODE
		hints[gozxing.EncodeHintType_ERROR_CORRECTION] = in.ECC
	case "datamatrix", "gs1-datamatrix":
		w, format = datamatrix.NewDataMatrixWriter(), gozxing.BarcodeFormat_DATA_MATRIX
	default:
		return write{}
	}
	if strings.HasPrefix(in.Symbology, "gs1-") {
		hints[gozxing.EncodeHintType_GS1_FORMAT] = true
		v = gs1.ElementString(v)
	} else if !latin1(v) {
		hints[gozxing.EncodeHintType_CHARACTER_SET] = "UTF-8"
	}
	return write{w, format, v, hints}
}

func latin1(v string) bool {
	for _, r := range v {
		if r > 0xff {
			return false
		}
	}
	return true
}

func Write(in any) any {
	e, _ := in.(write)
	if e.w == nil {
		return nil
	}
	m, err := e.w.Encode(e.v, e.format, 0, 0, e.hints)
	if err != nil {
		return nil
	}
	return m
}

func PrepareRead(c map[string]any) any { return value.Image(c) }

func Read(in any) any {
	img, _ := in.(*image.Gray)
	bmp, err := gozxing.NewBinaryBitmap(gozxing.NewHybridBinarizer(gozxing.NewLuminanceSourceFromImage(img)))
	if err != nil {
		return nil
	}
	hints := map[gozxing.DecodeHintType]any{gozxing.DecodeHintType_TRY_HARDER: true}
	var found []value.Found
	add := func(r *gozxing.Result) {
		t := value.Found{Format: r.GetBarcodeFormat().String(), Text: r.GetText()}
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
