// Package zint calls the backend of Zint 2.16.0 (BSD-3-Clause, https://github.com/zint/zint/tree/2.16.0), whose
// C sources are in this directory unchanged, through cgo.
package zint

/*
// Zint 2.16.0 backend, https://github.com/zint/zint/tree/2.16.0/backend
#cgo CFLAGS: -O2 -w -DZINT_NO_PNG
#cgo LDFLAGS: -lm
#include <stdlib.h>
#include "zint.h"

static int encode(struct zint_symbol *s, int symbology, int input_mode, int option_1, int option_2, int option_3,
		int eci, const unsigned char *data, int length) {
	ZBarcode_Reset(s);
	s->symbology = symbology;
	s->input_mode = input_mode;
	s->option_1 = option_1;
	s->option_2 = option_2;
	s->option_3 = option_3;
	s->eci = eci;
	return ZBarcode_Encode(s, data, length);
}

extern const unsigned short zint_pdf_bitpattern[2787];

static unsigned short pdf_pattern(int i) { return zint_pdf_bitpattern[i]; }

static int module(struct zint_symbol *s, int row, int col) {
	return (s->encoded_data[row][col >> 3] >> (col & 7)) & 1;
}
*/
import "C"

import (
	"errors"
	"unsafe"
)

const (
	C25Inter   = C.BARCODE_C25INTER
	Code39     = C.BARCODE_CODE39
	ExCode39   = C.BARCODE_EXCODE39
	EAN8       = C.BARCODE_EAN8
	EAN13      = C.BARCODE_EAN13
	GS1128     = C.BARCODE_GS1_128
	Code128    = C.BARCODE_CODE128
	UPCA       = C.BARCODE_UPCA
	UPCE       = C.BARCODE_UPCE
	ITF14      = C.BARCODE_ITF14
	PDF417     = C.BARCODE_PDF417
	QRCode     = C.BARCODE_QRCODE
	DataMatrix = C.BARCODE_DATAMATRIX
	Aztec      = C.BARCODE_AZTEC
	HanXin     = C.BARCODE_HANXIN
	DMSquare   = C.DM_SQUARE

	DataMode    = C.DATA_MODE
	UnicodeMode = C.UNICODE_MODE
	GS1Mode     = C.GS1_MODE
)

type Options struct {
	Symbology, InputMode, Option1, Option2, Option3, ECI int
}

type Symbol struct{ s *C.struct_zint_symbol }

func New() *Symbol { return &Symbol{C.ZBarcode_Create()} }

func (s *Symbol) Close() { C.ZBarcode_Delete(s.s) }

func (s *Symbol) Encode(o Options, data []byte) ([][]byte, error) {
	if len(data) == 0 {
		return nil, errors.New("empty")
	}
	p := (*C.uchar)(unsafe.Pointer(&data[0]))
	r := C.encode(s.s, C.int(o.Symbology), C.int(o.InputMode), C.int(o.Option1), C.int(o.Option2), C.int(o.Option3),
		C.int(o.ECI), p, C.int(len(data)))
	if r >= C.ZINT_ERROR {
		return nil, errors.New(C.GoString(&s.s.errtxt[0]))
	}
	rows := make([][]byte, s.s.rows)
	for y := range rows {
		row := make([]byte, s.s.width)
		for x := range row {
			row[x] = byte(C.module(s.s, C.int(y), C.int(x)))
		}
		rows[y] = row
	}
	return rows, nil
}

// PDF417Pattern is the first 16 modules of codeword i%929 of cluster 3*(i/929), from Zint 2.16.0
// backend/pdf417_tabs.h (https://github.com/zint/zint/tree/2.16.0/backend).
func PDF417Pattern(i int) uint16 { return uint16(C.pdf_pattern(C.int(i))) }
