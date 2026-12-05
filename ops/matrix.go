package ops

import (
	"encoding/hex"
	"fmt"
	"strconv"
	"strings"
	"unicode/utf8"

	"golang.org/x/text/encoding"
	"golang.org/x/text/encoding/charmap"
	"golang.org/x/text/encoding/japanese"
	"golang.org/x/text/encoding/korean"
	"golang.org/x/text/encoding/simplifiedchinese"
	"golang.org/x/text/encoding/traditionalchinese"
	"golang.org/x/text/encoding/unicode"
	"golang.org/x/text/encoding/unicode/utf32"

	"github.com/ZhijieGears/barcode/gen"
)

type Matrix struct {
	Rows, Cols int
	Dark       []bool
	Func       []bool
	Coverable  []bool
	Owner      []int32
	BlockOf    []int
	Budget     []int
	Quiet      int
	RowHeight  int
	Size, ECC  string
	Mask, ECI  int
}

func newMatrix(rows, cols int) *Matrix {
	m := &Matrix{
		Rows: rows, Cols: cols, Dark: make([]bool, rows*cols), Func: make([]bool, rows*cols), Mask: -1, ECI: -1,
		RowHeight: 1,
	}
	return m
}

func (m *Matrix) set(r, c int, dark bool) {
	m.Dark[r*m.Cols+c] = dark
	m.Func[r*m.Cols+c] = true
}

type MatrixOptions struct {
	Symbology gen.EncodeMatrixRequestSymbology
	Hex       bool
	ECI       int
	ECC       string
	Size      string
	Mask      int
	Columns   int
	Rectangle bool
}

func (o MatrixOptions) gs1() bool { return strings.HasPrefix(string(o.Symbology), "gs1-") }

func badOption(format string, a ...any) error {
	return &RequestError{Detail: fmt.Sprintf(format, a...)}
}

func MatrixOptionsOf(req *gen.EncodeMatrixRequest) (MatrixOptions, error) {
	o := MatrixOptions{
		Symbology: req.Symbology, Hex: req.Input.Or(gen.EncodeMatrixRequestInputText) == gen.EncodeMatrixRequestInputHex,
		ECI: req.Eci.Or(-1), ECC: req.Ecc.Or(""), Size: req.Size.Or(""), Mask: req.Mask.Or(-1),
		Columns: req.Columns.Or(0), Rectangle: req.Shape.Or(gen.EncodeMatrixRequestShapeSquare) == gen.EncodeMatrixRequestShapeRectangle,
	}
	sym := string(o.Symbology)
	if o.gs1() && (o.ECI >= 0 || o.Hex) {
		return o, badOption("%s takes GS1 AI data as text, without eci", sym)
	}
	if o.ECI >= 0 && !o.Hex {
		if _, ok := eciCharset(o.ECI); !ok {
			return o, badOption("eci %d has no supported character set for text input", o.ECI)
		}
	}
	kind := symKind(o.Symbology)
	if o.ECC != "" {
		ok := false
		switch kind {
		case kindQR:
			ok = strings.Contains("LMQH", o.ECC) && len(o.ECC) == 1
		case kindHanXin:
			ok = o.ECC == "L1" || o.ECC == "L2" || o.ECC == "L3" || o.ECC == "L4"
		case kindPDF417:
			n, err := strconv.Atoi(o.ECC)
			ok = err == nil && n >= 0 && n <= 8 && len(o.ECC) == 1
		case kindAztec:
			n, err := strconv.Atoi(o.ECC)
			ok = err == nil && n >= 5 && n <= 95 && strconv.Itoa(n) == o.ECC
		case kindDataMatrix:
		}
		if !ok {
			return o, badOption("ecc %q is not a level of %s", o.ECC, sym)
		}
	}
	if o.Size != "" {
		if _, err := parseSize(kind, o.Size); err != nil {
			return o, err
		}
	}
	if o.Mask >= 0 && kind != kindQR && (kind != kindHanXin || o.Mask > 3) {
		return o, badOption("mask %d is not a mask of %s", o.Mask, sym)
	}
	if o.Columns > 0 && kind != kindPDF417 {
		return o, badOption("columns is for pdf417")
	}
	if o.Rectangle && kind != kindDataMatrix {
		return o, badOption("shape is for datamatrix")
	}
	if req.Logo.Set && kind != kindQR {
		return o, badOption("%s takes no logo", sym)
	}
	return o, nil
}

type symbolKind int

const (
	kindQR symbolKind = iota
	kindDataMatrix
	kindPDF417
	kindAztec
	kindHanXin
)

func symKind(s gen.EncodeMatrixRequestSymbology) symbolKind {
	switch s {
	case gen.EncodeMatrixRequestSymbologyQr, gen.EncodeMatrixRequestSymbologyGs1Qr:
		return kindQR
	case gen.EncodeMatrixRequestSymbologyDatamatrix, gen.EncodeMatrixRequestSymbologyGs1Datamatrix:
		return kindDataMatrix
	case gen.EncodeMatrixRequestSymbologyPdf417:
		return kindPDF417
	case gen.EncodeMatrixRequestSymbologyAztec, gen.EncodeMatrixRequestSymbologyGs1Aztec:
		return kindAztec
	case gen.EncodeMatrixRequestSymbologyHanxin:
		return kindHanXin
	}
	return kindQR
}

func parseSize(k symbolKind, s string) (int, error) {
	bad := badOption("size %q is not a size of this symbology", s)
	switch k {
	case kindQR, kindHanXin:
		n, err := strconv.Atoi(s)
		top := 40
		if k == kindHanXin {
			top = 84
		}
		if err != nil || n < 1 || n > top || strconv.Itoa(n) != s {
			return 0, bad
		}
		return n, nil
	case kindAztec:
		if c, ok := strings.CutPrefix(s, "c"); ok {
			n, err := strconv.Atoi(c)
			if err != nil || n < 1 || n > 4 || strconv.Itoa(n) != c {
				return 0, bad
			}
			return -n, nil
		}
		n, err := strconv.Atoi(s)
		if err != nil || n < 1 || n > 32 || strconv.Itoa(n) != s {
			return 0, bad
		}
		return n, nil
	case kindDataMatrix:
		for i, z := range dmSizes {
			if fmt.Sprintf("%dx%d", z.rows, z.cols) == s {
				return i, nil
			}
		}
		return 0, bad
	case kindPDF417:
		return 0, badOption("size is not an option of pdf417; give columns")
	}
	return 0, bad
}

// Character sets of the ECI assignments, AIM ITS/04-023:2022 table 3; 27 is US-ASCII and 29 GB 2312 (the GBK
// characters with both bytes from 0xA1 to 0xFE).
func eciCharset(eci int) (encoding.Encoding, bool) {
	switch eci {
	case 3:
		return charmap.ISO8859_1, true
	case 4:
		return charmap.ISO8859_2, true
	case 5:
		return charmap.ISO8859_3, true
	case 6:
		return charmap.ISO8859_4, true
	case 7:
		return charmap.ISO8859_5, true
	case 8:
		return charmap.ISO8859_6, true
	case 9:
		return charmap.ISO8859_7, true
	case 10:
		return charmap.ISO8859_8, true
	case 11:
		return charmap.ISO8859_9, true
	case 12:
		return charmap.ISO8859_10, true
	case 15:
		return charmap.ISO8859_13, true
	case 16:
		return charmap.ISO8859_14, true
	case 17:
		return charmap.ISO8859_15, true
	case 18:
		return charmap.ISO8859_16, true
	case 20:
		return japanese.ShiftJIS, true
	case 21:
		return charmap.Windows1250, true
	case 22:
		return charmap.Windows1251, true
	case 23:
		return charmap.Windows1252, true
	case 24:
		return charmap.Windows1256, true
	case 25:
		return unicode.UTF16(unicode.BigEndian, unicode.IgnoreBOM), true
	case 26, 27:
		return encoding.Nop, true
	case 28:
		return traditionalchinese.Big5, true
	case 29, 31:
		return simplifiedchinese.GBK, true
	case 30:
		return korean.EUCKR, true
	case 32:
		return simplifiedchinese.GB18030, true
	case 33:
		return unicode.UTF16(unicode.LittleEndian, unicode.IgnoreBOM), true
	case 34:
		return utf32.UTF32(utf32.BigEndian, utf32.IgnoreBOM), true
	case 35:
		return utf32.UTF32(utf32.LittleEndian, utf32.IgnoreBOM), true
	}
	return nil, false
}

type payload struct {
	data []int
	eci  int
	gs1  bool
	sjis bool
	gb   bool
}

func encodeText(eci int, v string) ([]byte, bool) {
	switch eci {
	case 26:
		return []byte(v), utf8.ValidString(v)
	case 27:
		for i := 0; i < len(v); i++ {
			if v[i] >= 0x80 {
				return nil, false
			}
		}
		return []byte(v), true
	}
	cs, _ := eciCharset(eci)
	b, err := cs.NewEncoder().Bytes([]byte(v))
	if err != nil {
		return nil, false
	}
	if eci == 29 {
		for i := 0; i < len(b); i++ {
			if b[i] >= 0x80 {
				if i+1 >= len(b) || b[i] < 0xa1 || b[i] == 0xff || b[i+1] < 0xa1 || b[i+1] == 0xff {
					return nil, false
				}
				i++
			}
		}
	}
	return b, true
}

func payloadOf(v string, o MatrixOptions) (payload, gen.ValueProblem) {
	if v == "" {
		return payload{}, ProblemEmpty
	}
	if o.gs1() {
		d, _, p := gs1Data(v)
		return payload{data: d, eci: -1, gs1: true}, p
	}
	var b []byte
	p := payload{eci: o.ECI}
	switch {
	case o.Hex:
		var err error
		if b, err = hex.DecodeString(v); err != nil {
			return p, ProblemSyntax
		}
	case o.ECI >= 0:
		var ok bool
		if b, ok = encodeText(o.ECI, v); !ok {
			return p, ProblemCharset
		}
		p.sjis, p.gb = o.ECI == 20, o.ECI == 29 || o.ECI == 31 || o.ECI == 32
	default:
		var ok bool
		switch b, ok = encodeText(3, v); {
		case ok:
		case symKind(o.Symbology) == kindHanXin:
			if b, ok = encodeText(32, v); !ok {
				return p, ProblemCharset
			}
			p.eci, p.gb = 32, true
		default:
			b, p.eci = []byte(v), 26
		}
	}
	p.data = make([]int, len(b))
	for i, c := range b {
		p.data[i] = int(c)
	}
	return p, ""
}

func EncodeMatrix(v string, o MatrixOptions) (*Matrix, gen.ValueProblem) {
	p, prob := payloadOf(v, o)
	if prob != "" {
		return nil, prob
	}
	switch symKind(o.Symbology) {
	case kindQR:
		return encodeQR(p, o)
	case kindDataMatrix:
		return encodeDataMatrix(p, o)
	case kindPDF417:
		return encodePDF417(p, o)
	case kindAztec:
		return encodeAztec(p, o)
	case kindHanXin:
		return encodeHanXin(p, o)
	}
	return nil, ProblemCharset
}

func MatrixResult(v string, m *Matrix, p gen.ValueProblem) gen.MatrixResult {
	if p != "" {
		return gen.MatrixResult{Value: v, Problems: []gen.ValueProblem{p}}
	}
	rows := make([]string, 0, m.Rows*m.RowHeight)
	b := make([]byte, m.Cols)
	for r := range m.Rows {
		for c := range m.Cols {
			b[c] = '0'
			if m.Dark[r*m.Cols+c] {
				b[c] = '1'
			}
		}
		for range m.RowHeight {
			rows = append(rows, string(b))
		}
	}
	res := gen.MatrixResult{
		Value: v, Valid: true, Problems: []gen.ValueProblem{}, Modules: rows, QuietZone: gen.NewOptInt(m.Quiet),
		Size: gen.NewOptString(m.Size), Ecc: gen.NewOptString(m.ECC),
	}
	if m.Mask >= 0 {
		res.Mask = gen.NewOptInt(m.Mask)
	}
	if m.ECI >= 0 {
		res.Eci = gen.NewOptInt(m.ECI)
	}
	return res
}

func MatrixCanvas(m *Matrix, logo *LogoPlace) *canvas {
	q := float64(m.Quiet)
	c := &canvas{w: float64(m.Cols) + 2*q, h: float64(m.Rows*m.RowHeight) + 2*q}
	hidden := func(r, col int) bool {
		return logo != nil && r >= logo.R0 && r < logo.R1 && col >= logo.C0 && col < logo.C1
	}
	for r := range m.Rows {
		for col := 0; col < m.Cols; {
			if !m.Dark[r*m.Cols+col] || hidden(r, col) {
				col++
				continue
			}
			e := col
			for e < m.Cols && m.Dark[r*m.Cols+e] && !hidden(r, e) {
				e++
			}
			c.rect(q+float64(col), q+float64(r*m.RowHeight), float64(e-col), float64(m.RowHeight))
			col = e
		}
	}
	if logo != nil {
		c.image = logo.Image
		c.imageBox = [4]float64{q + logo.X, q + logo.Y, logo.W, logo.H}
	}
	return c
}
