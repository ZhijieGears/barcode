package compare

import (
	"image"
	"image/color"
	"slices"
	"strings"
	"unicode/utf8"

	"github.com/boombuler/barcode"
	baztec "github.com/boombuler/barcode/aztec"
	bdatamatrix "github.com/boombuler/barcode/datamatrix"
	bpdf417 "github.com/boombuler/barcode/pdf417"
	bqr "github.com/boombuler/barcode/qr"
	"github.com/makiuchi-d/gozxing"
	"github.com/makiuchi-d/gozxing/aztec"
	"github.com/makiuchi-d/gozxing/datamatrix"
	"github.com/makiuchi-d/gozxing/qrcode"
	skip2 "github.com/skip2/go-qrcode"
	yeqown "github.com/yeqown/go-qrcode/v2"

	"github.com/ZhijieGears/barcode/gen"
	"github.com/ZhijieGears/barcode/ops"

	"github.com/ZhijieGears/barcode/bench/rustcall"
	"github.com/ZhijieGears/barcode/bench/zint"
)

var (
	ownMatrixCandidate  = Candidate{Own, ownMatrix, ownMatrixModules, "own-matrix"}
	zintMatrixCandidate = Candidate{"Zint", zintMatrix, rowsModules, "zint-matrix"}
	boombulerMatrix     = Candidate{"boombuler/barcode", boombulerMatrixEncode, boombulerMatrixModules, "boombuler-matrix"}
)

var (
	qrCandidates = slices.Concat([]Candidate{
		ownMatrixCandidate, boombulerMatrix,
		{"skip2/go-qrcode", skip2QR, rowsModules, "skip2"},
		{"yeqown/go-qrcode", yeqownQR, rowsModules, "yeqown"},
		{"makiuchi-d/gozxing", gozxingMatrix, rowsModules, "gozxing-matrix"},
		zintMatrixCandidate,
	}, rustCandidates("qrcode", rustcall.LibQRCode), rustCandidates("fast_qr", rustcall.LibFastQR),
		rustCandidates("rxing", rustcall.LibRxing))
	dataMatrixCandidates = slices.Concat([]Candidate{
		ownMatrixCandidate, boombulerMatrix,
		{"makiuchi-d/gozxing", gozxingMatrix, rowsModules, "gozxing-matrix"},
		zintMatrixCandidate,
	}, rustCandidates("datamatrix", rustcall.LibDataMatrix), rustCandidates("rxing", rustcall.LibRxing))
	pdf417Candidates = slices.Concat([]Candidate{ownMatrixCandidate, boombulerMatrix, zintMatrixCandidate},
		rustCandidates("rxing", rustcall.LibRxing))
	aztecCandidates = slices.Concat([]Candidate{ownMatrixCandidate, boombulerMatrix, zintMatrixCandidate},
		rustCandidates("rxing", rustcall.LibRxing))
	hanXinCandidates = []Candidate{ownMatrixCandidate, zintMatrixCandidate}
)

func latin1(v string) bool {
	for _, r := range v {
		if r > 0xff {
			return false
		}
	}
	return true
}

func ownMatrix(in Input) func() any {
	o := ops.MatrixOptions{Symbology: gen.EncodeMatrixRequestSymbology(in.Symbology), ECC: in.ECC, Mask: -1, ECI: -1}
	return func() any {
		m, p := ops.EncodeMatrix(in.Value, o)
		if p != "" {
			return nil
		}
		return m
	}
}

func ownMatrixModules(out any) string {
	m, ok := out.(*ops.Matrix)
	if !ok {
		return ""
	}
	return strings.Join(ops.MatrixResult("", m, "").Modules, "\n")
}

func rowsModules(out any) string {
	rows, ok := out.([][]byte)
	if !ok {
		return ""
	}
	var b strings.Builder
	for _, r := range rows {
		if b.Len() > 0 {
			b.WriteByte('\n')
		}
		for _, v := range r {
			b.WriteByte('0' + v)
		}
	}
	return b.String()
}

func zintMatrix(in Input) func() any {
	o := zint.Options{InputMode: zint.UnicodeMode, ECI: 0}
	v := in.Value
	switch in.Symbology {
	case "qr", "gs1-qr":
		o.Symbology, o.Option1 = zint.QRCode, strings.Index("LMQH", in.ECC)+1
	case "datamatrix", "gs1-datamatrix":
		o.Symbology, o.Option3 = zint.DataMatrix, zint.DMSquare
	case "pdf417":
		o.Symbology, o.Option1 = zint.PDF417, int(in.ECC[0]-'0')
	case "aztec", "gs1-aztec":
		o.Symbology, o.Option1 = zint.Aztec, map[string]int{"10": 1, "23": 2, "36": 3, "50": 4}[in.ECC]
	case "hanxin":
		o.Symbology, o.Option1 = zint.HanXin, int(in.ECC[1]-'0')
	}
	switch {
	case strings.HasPrefix(in.Symbology, "gs1-"):
		o.InputMode = zint.GS1Mode
		v = strings.NewReplacer("(", "[", ")", "]").Replace(v)
	case !latin1(v) && in.Symbology == "hanxin":
		o.ECI = 32
	case !latin1(v):
		o.ECI = 26
	}
	s := zint.New()
	data := []byte(v)
	return func() any {
		rows, err := s.Encode(o, data)
		if err != nil {
			return nil
		}
		return rows
	}
}

func boombulerMatrixEncode(in Input) func() any {
	v := in.Value
	var f func() (barcode.Barcode, error)
	switch in.Symbology {
	case "qr":
		level := map[string]bqr.ErrorCorrectionLevel{"L": bqr.L, "M": bqr.M, "Q": bqr.Q, "H": bqr.H}[in.ECC]
		f = func() (barcode.Barcode, error) { return bqr.Encode(v, level, bqr.Auto) }
	case "datamatrix":
		f = func() (barcode.Barcode, error) { return bdatamatrix.Encode(v) }
	case "pdf417":
		level := in.ECC[0] - '0'
		f = func() (barcode.Barcode, error) { return bpdf417.Encode(v, level) }
	case "aztec":
		percent := map[string]int{"23": 23, "50": 50}[in.ECC]
		f = func() (barcode.Barcode, error) { return baztec.Encode([]byte(v), percent, 0) }
	default:
		return func() any { return nil }
	}
	return func() any {
		b, err := f()
		if err != nil {
			return nil
		}
		return b
	}
}

func boombulerMatrixModules(out any) string {
	b, ok := out.(barcode.Barcode)
	if !ok {
		return ""
	}
	r := b.Bounds()
	rows := make([][]byte, r.Dy())
	for y := range rows {
		rows[y] = make([]byte, r.Dx())
		for x := range rows[y] {
			if c, _, _, _ := b.At(r.Min.X+x, r.Min.Y+y).RGBA(); c < 0x8000 {
				rows[y][x] = 1
			}
		}
	}
	return rowsModules(rows)
}

func skip2QR(in Input) func() any {
	if in.Symbology != "qr" {
		return func() any { return nil }
	}
	level := map[string]skip2.RecoveryLevel{"L": skip2.Low, "M": skip2.Medium, "Q": skip2.High, "H": skip2.Highest}[in.ECC]
	return func() any {
		q, err := skip2.New(in.Value, level)
		if err != nil {
			return nil
		}
		q.DisableBorder = true
		return boolRows(q.Bitmap())
	}
}

func boolRows(bm [][]bool) [][]byte {
	rows := make([][]byte, len(bm))
	for y, r := range bm {
		rows[y] = make([]byte, len(r))
		for x, v := range r {
			if v {
				rows[y][x] = 1
			}
		}
	}
	return rows
}

type yeqownCapture struct{ rows [][]byte }

func (c *yeqownCapture) Write(m yeqown.Matrix) error {
	c.rows = boolRows(m.Bitmap())
	return nil
}

func (c *yeqownCapture) Close() error { return nil }

func yeqownQR(in Input) func() any {
	if in.Symbology != "qr" {
		return func() any { return nil }
	}
	level := map[string]yeqown.EncodeOption{
		"L": yeqown.WithErrorCorrectionLevel(yeqown.ErrorCorrectionLow),
		"M": yeqown.WithErrorCorrectionLevel(yeqown.ErrorCorrectionMedium),
		"Q": yeqown.WithErrorCorrectionLevel(yeqown.ErrorCorrectionQuart),
		"H": yeqown.WithErrorCorrectionLevel(yeqown.ErrorCorrectionHighest),
	}[in.ECC]
	return func() any {
		q, err := yeqown.NewWith(in.Value, level)
		if err != nil {
			return nil
		}
		c := &yeqownCapture{}
		if err := q.Save(c); err != nil {
			return nil
		}
		return c.rows
	}
}

func gozxingMatrix(in Input) func() any {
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
		return func() any { return nil }
	}
	if strings.HasPrefix(in.Symbology, "gs1-") {
		hints[gozxing.EncodeHintType_GS1_FORMAT] = true
		v = strings.ReplaceAll(gs1ElementString(v), "\x1d", "\u001d")
	} else if !latin1(v) {
		hints[gozxing.EncodeHintType_CHARACTER_SET] = "UTF-8"
	}
	return func() any {
		m, err := w.Encode(v, format, 0, 0, hints)
		if err != nil {
			return nil
		}
		rows := make([][]byte, m.GetHeight())
		for y := range rows {
			rows[y] = make([]byte, m.GetWidth())
			for x := range rows[y] {
				if m.Get(x, y) {
					rows[y][x] = 1
				}
			}
		}
		return rows
	}
}

func gs1ElementString(v string) string {
	l, p := ops.EncodeLinear(gen.EncodeLinearRequestSymbologyGs1128, v, ops.LinearOptions{})
	if p != "" {
		return ""
	}
	return l.Data
}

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
