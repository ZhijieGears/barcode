//go:build native

// Package zxingcpp calls the readers of zxing-cpp 3.2.1 (Apache-2.0, https://github.com/zxing-cpp/zxing-cpp/tree/v3.2.1),
// whose core/src files are in this directory and its subdirectories unchanged, through its C API (ZXingC.h).
package zxingcpp

/*
// zxing-cpp 3.2.1 C API, https://github.com/zxing-cpp/zxing-cpp/blob/v3.2.1/core/src/ZXingC.h
#cgo CXXFLAGS: -std=c++20 -O2 -w -DZXING_INTERNAL -DZXING_C_API -I${SRCDIR}
#cgo CFLAGS: -DZXING_C_API -I${SRCDIR}
#cgo LDFLAGS: -lstdc++ -lm
#include <stdlib.h>
#include "ZXingC.h"
*/
import "C"

import (
	"unsafe"

	_ "github.com/ZhijieGears/barcode/bench/zxingcpp/aztec"
	_ "github.com/ZhijieGears/barcode/bench/zxingcpp/datamatrix"
	_ "github.com/ZhijieGears/barcode/bench/zxingcpp/libzueci"
	_ "github.com/ZhijieGears/barcode/bench/zxingcpp/maxicode"
	_ "github.com/ZhijieGears/barcode/bench/zxingcpp/oned"
	_ "github.com/ZhijieGears/barcode/bench/zxingcpp/pdf417"
	_ "github.com/ZhijieGears/barcode/bench/zxingcpp/qrcode"
)

type Point struct{ X, Y int }

type Result struct {
	Format     string
	Identifier string
	Text       string
	Bytes      []byte
	Position   [4]Point
}

func Read(gray []byte, width, height int) []Result { return read(gray, width, height, false) }

// Verify also reads EAN add-ons (EanAddOnSymbol Read of zxing-cpp 3.2.1) and gives the ISO/IEC 15424 symbology
// identifiers, for the vectors that bench/vectors writes.
func Verify(gray []byte, width, height int) []Result { return read(gray, width, height, true) }

func read(gray []byte, width, height int, verify bool) []Result {
	if len(gray) == 0 {
		return nil
	}
	iv := C.ZXing_ImageView_new((*C.uint8_t)(unsafe.Pointer(&gray[0])), C.int(width), C.int(height),
		C.ZXing_ImageFormat_Lum, C.int(width), 0)
	if iv == nil {
		return nil
	}
	defer C.ZXing_ImageView_delete(iv)
	opts := C.ZXing_ReaderOptions_new()
	defer C.ZXing_ReaderOptions_delete(opts)
	C.ZXing_ReaderOptions_setTextMode(opts, C.ZXing_TextMode_Plain)
	if verify {
		C.ZXing_ReaderOptions_setEanAddOnSymbol(opts, C.ZXing_EanAddOnSymbol_Read)
	}
	bs := C.ZXing_ReadBarcodes(iv, opts)
	if bs == nil {
		return nil
	}
	defer C.ZXing_Barcodes_delete(bs)
	n := int(C.ZXing_Barcodes_size(bs))
	out := make([]Result, 0, n)
	for i := range n {
		b := C.ZXing_Barcodes_at(bs, C.int(i))
		f := C.ZXing_BarcodeFormatToString(C.ZXing_Barcode_format(b))
		t := C.ZXing_Barcode_text(b)
		var l C.int
		by := C.ZXing_Barcode_bytes(b, &l)
		p := C.ZXing_Barcode_position(b)
		out = append(out, Result{
			Format: C.GoString(f), Text: C.GoString(t), Bytes: C.GoBytes(unsafe.Pointer(by), l),
			Position: [4]Point{
				{int(p.topLeft.x), int(p.topLeft.y)},
				{int(p.topRight.x), int(p.topRight.y)},
				{int(p.bottomRight.x), int(p.bottomRight.y)},
				{int(p.bottomLeft.x), int(p.bottomLeft.y)},
			},
		})
		if verify {
			id := C.ZXing_Barcode_symbologyIdentifier(b)
			out[len(out)-1].Identifier = C.GoString(id)
			C.ZXing_free(unsafe.Pointer(id))
		}
		C.ZXing_free(unsafe.Pointer(f))
		C.ZXing_free(unsafe.Pointer(t))
		C.ZXing_free(unsafe.Pointer(by))
	}
	return out
}
