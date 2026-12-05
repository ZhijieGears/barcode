package ops

import (
	"github.com/ZhijieGears/barcode/gen"
)

// Linear is a laid out linear symbol. Positions are in modules from the first bar.
type Linear struct {
	Bars  []byte
	Quiet [2]int
	Data  string
	Text  string
	// Long marks the bars that reach below the others into the text (EAN and UPC guard patterns).
	Long []bool
	// AddOn is the module where an EAN or UPC add-on starts; its bars start below its text.
	AddOn int
	// Digits places the text of EAN and UPC digit by digit; empty means Text centred below the bars.
	Digits []placed
	// Bearer is the width of the bearer bar frame around the symbol and its quiet zones (ITF-14).
	Bearer int
	// DefaultHeight is the bar height when the request gives none.
	DefaultHeight int
}

type placed struct {
	s   string
	x   float64
	top bool
}

type LinearOptions struct {
	AddCheck bool
}

func EncodeLinear(sym gen.EncodeLinearRequestSymbology, v string, o LinearOptions) (*Linear, gen.ValueProblem) {
	switch sym {
	case gen.EncodeLinearRequestSymbologyCode128:
		return encodeCode128(v)
	case gen.EncodeLinearRequestSymbologyGs1128:
		return encodeGS1128(v)
	case gen.EncodeLinearRequestSymbologyEan13:
		return encodeEANUPC(ean13, v)
	case gen.EncodeLinearRequestSymbologyEan8:
		return encodeEANUPC(ean8, v)
	case gen.EncodeLinearRequestSymbologyUpcA:
		return encodeEANUPC(upcA, v)
	case gen.EncodeLinearRequestSymbologyUpcE:
		return encodeEANUPC(upcE, v)
	case gen.EncodeLinearRequestSymbologyCode39:
		return encodeCode39(v, false, o.AddCheck)
	case gen.EncodeLinearRequestSymbologyCode39FullASCII:
		return encodeCode39(v, true, o.AddCheck)
	case gen.EncodeLinearRequestSymbologyItf:
		return encodeITF(v, o.AddCheck)
	case gen.EncodeLinearRequestSymbologyItf14:
		return encodeITF14(v)
	}
	return nil, ProblemCharset
}

func LinearResult(v string, l *Linear, p gen.ValueProblem) gen.LinearResult {
	if p != "" {
		return gen.LinearResult{Value: v, Problems: []gen.ValueProblem{p}}
	}
	mods := make([]byte, len(l.Bars))
	for i, b := range l.Bars {
		mods[i] = '0' + b
	}
	return gen.LinearResult{
		Value: v, Valid: true, Problems: []gen.ValueProblem{},
		Data: gen.NewOptString(l.Data), Text: gen.NewOptString(l.Text), Modules: gen.NewOptString(string(mods)),
		QuietZone: []int{l.Quiet[0], l.Quiet[1]},
	}
}

func LinearHeight(l *Linear) int {
	if l.DefaultHeight > 0 {
		return l.DefaultHeight
	}
	return max(50, (len(l.Bars)*15+99)/100)
}
