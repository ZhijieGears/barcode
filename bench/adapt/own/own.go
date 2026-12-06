// Package own runs the Gear's own encoders (ops) on the encode cases.
package own

import (
	"github.com/ZhijieGears/barcode/gen"
	"github.com/ZhijieGears/barcode/ops"

	"github.com/ZhijieGears/barcode/bench/adapt/value"
)

type linear struct {
	sym gen.EncodeLinearRequestSymbology
	v   string
	o   ops.LinearOptions
}

func PrepareLinear(c map[string]any) any {
	in := value.LinearOf(c)
	return linear{gen.EncodeLinearRequestSymbology(in.Symbology), in.Value, ops.LinearOptions{AddCheck: in.AddCheck}}
}

func Linear(in any) any {
	l, _ := in.(linear)
	r, p := ops.EncodeLinear(l.sym, l.v, l.o)
	if p != "" {
		return nil
	}
	return r
}

type matrix struct {
	v string
	o ops.MatrixOptions
}

func PrepareMatrix(c map[string]any) any {
	in := value.MatrixOf(c)
	return matrix{in.Value, ops.MatrixOptions{Symbology: gen.EncodeMatrixRequestSymbology(in.Symbology), ECC: in.ECC, Mask: -1, ECI: -1}}
}

func Matrix(in any) any {
	m, _ := in.(matrix)
	r, p := ops.EncodeMatrix(m.v, m.o)
	if p != "" {
		return nil
	}
	return r
}
