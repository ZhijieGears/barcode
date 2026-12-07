package compare

import (
	"fmt"
	"slices"
	"strings"

	"github.com/boombuler/barcode"
	"github.com/makiuchi-d/gozxing"

	"github.com/ZhijieGears/devkit/go/bench"

	"github.com/ZhijieGears/barcode/internal/casejson"
	"github.com/ZhijieGears/barcode/ops"
	"github.com/ZhijieGears/barcode/tests/make/gs1"

	"github.com/ZhijieGears/barcode/bench/adapt/boombuler"
	zxgo "github.com/ZhijieGears/barcode/bench/adapt/gozxing"
	"github.com/ZhijieGears/barcode/bench/adapt/own"
	"github.com/ZhijieGears/barcode/bench/adapt/skip2"
	"github.com/ZhijieGears/barcode/bench/adapt/value"
	"github.com/ZhijieGears/barcode/bench/adapt/yeqown"
	"github.com/ZhijieGears/barcode/bench/adapt/zint"
	"github.com/ZhijieGears/barcode/bench/adapt/zxingwasm"
	"github.com/ZhijieGears/barcode/bench/cases"
	"github.com/ZhijieGears/barcode/bench/readimages"
)

const Own = "自己写"

type Candidate struct {
	Name      string
	Footprint string
	Prepare   func(c map[string]any) any
	Run       func(in any) any
}

func (c Candidate) Input(k map[string]any) any {
	if c.Prepare == nil {
		return k
	}
	return c.Prepare(k)
}

type Part struct {
	Name       string
	Input      []string
	Candidates []Candidate
	Check      func(got any, k map[string]any) bool
}

// footprint names the footprint program of a candidate in a part that is timed (launchpad docs/platform/gears.md
// section 2.3: two or more candidates pass fit); the other parts are not timed and have none.
func footprint(timed bool, program string) string {
	if !timed {
		return ""
	}
	return program
}

func linearCandidates(timed bool, slug string) []Candidate {
	return []Candidate{
		{Name: Own, Footprint: footprint(timed, "own-"+slug), Prepare: own.PrepareLinear, Run: own.Linear},
		{Name: "boombuler/barcode", Footprint: footprint(timed, "boombuler-"+slug), Prepare: boombuler.PrepareLinear, Run: boombuler.Run},
		{Name: "makiuchi-d/gozxing", Footprint: footprint(timed, "gozxing-"+slug), Prepare: zxgo.PrepareLinear, Run: zxgo.Write},
		{Name: "Zint@cgo", Footprint: footprint(timed, "zint-"+slug), Prepare: zint.PrepareLinear, Run: zint.Run},
	}
}

func matrixCandidates(timed bool, slug string, others ...string) []Candidate {
	all := map[string]Candidate{
		"boombuler/barcode":  {Name: "boombuler/barcode", Footprint: footprint(timed, "boombuler-"+slug), Prepare: boombuler.PrepareMatrix, Run: boombuler.Run},
		"skip2/go-qrcode":    {Name: "skip2/go-qrcode", Footprint: footprint(timed, "skip2-"+slug), Prepare: skip2.Prepare, Run: skip2.Run},
		"yeqown/go-qrcode":   {Name: "yeqown/go-qrcode", Footprint: footprint(timed, "yeqown-"+slug), Prepare: yeqown.Prepare, Run: yeqown.Run},
		"makiuchi-d/gozxing": {Name: "makiuchi-d/gozxing", Footprint: footprint(timed, "gozxing-"+slug), Prepare: zxgo.PrepareMatrix, Run: zxgo.Write},
		"Zint@cgo":           {Name: "Zint@cgo", Footprint: footprint(timed, "zint-"+slug), Prepare: zint.PrepareMatrix, Run: zint.Run},
	}
	out := []Candidate{{Name: Own, Footprint: footprint(timed, "own-"+slug), Prepare: own.PrepareMatrix, Run: own.Matrix}}
	for _, o := range others {
		out = append(out, all[o])
	}
	return out
}

func readCandidates(timed bool, slug string) []Candidate {
	return slices.Concat([]Candidate{
		{Name: "makiuchi-d/gozxing", Footprint: footprint(timed, "gozxing-"+slug), Prepare: zxgo.PrepareRead, Run: zxgo.Read},
		{Name: "zxing-cpp@wasm", Footprint: footprint(timed, "zxingwasm-"+slug), Prepare: zxingwasm.Prepare, Run: zxingwasm.Run},
	}, nativeRead(timed, slug))
}

// failingFit leaves the footprint out of the candidates that fail some of a part's cases: a part compared on
// passing every case does not time them (launchpad docs/platform/gears.md section 2.3).
func failingFit(cs []Candidate, names ...string) []Candidate {
	for i := range cs {
		if slices.Contains(names, cs[i].Name) {
			cs[i].Footprint = ""
		}
	}
	return cs
}

var Parts = []Part{
	{Name: "Code 128 与 GS1-128", Candidates: linearCandidates(false, "code128"), Check: checkLinear},
	{Name: "EAN 与 UPC", Candidates: linearCandidates(false, "ean"), Check: checkLinear},
	{Name: "Code 39", Candidates: linearCandidates(true, "code39"), Check: checkLinear},
	{Name: "ITF", Candidates: linearCandidates(true, "itf"), Check: checkLinear},
	{Name: "QR", Candidates: failingFit(matrixCandidates(true, "qr", "boombuler/barcode", "skip2/go-qrcode", "yeqown/go-qrcode", "makiuchi-d/gozxing", "Zint@cgo"), "boombuler/barcode", "skip2/go-qrcode", "yeqown/go-qrcode"), Check: checkMatrix},
	{Name: "Data Matrix", Candidates: failingFit(matrixCandidates(true, "datamatrix", "boombuler/barcode", "makiuchi-d/gozxing", "Zint@cgo"), "boombuler/barcode", "makiuchi-d/gozxing"), Check: checkMatrix},
	{Name: "PDF417", Candidates: failingFit(matrixCandidates(true, "pdf417", "boombuler/barcode", "Zint@cgo"), "boombuler/barcode"), Check: checkMatrix},
	{Name: "Aztec", Candidates: failingFit(matrixCandidates(true, "aztec", "boombuler/barcode", "Zint@cgo"), "boombuler/barcode"), Check: checkMatrix},
	{Name: "汉信码", Candidates: matrixCandidates(false, "hanxin", "Zint@cgo"), Check: checkHanXin},
	{Name: "清晰图像", Candidates: readCandidates(false, "clear"), Check: checkRead},
	{Name: "模糊", Candidates: readCandidates(true, "blurred"), Check: checkRead},
	{Name: "倾斜", Candidates: readCandidates(true, "tilted"), Check: checkRead},
	{Name: "反光", Candidates: readCandidates(true, "glared"), Check: checkRead},
	{Name: "一图多码", Candidates: readCandidates(true, "multi"), Check: checkRead},
	{Name: "实拍照片", Candidates: readCandidates(true, "photos"), Check: checkRead},
}

func Find(names []string) ([]Part, error) {
	if len(names) == 0 {
		return Parts, nil
	}
	var out []Part
	for _, n := range names {
		i := slices.IndexFunc(Parts, func(p Part) bool { return p.Name == n })
		if i < 0 {
			return nil, fmt.Errorf("no part named %q", n)
		}
		out = append(out, Parts[i])
	}
	return out, nil
}

func (p Part) Cases(root string) ([]map[string]any, []string, error) {
	src, err := cases.Of(p.Name)
	if err != nil {
		return nil, nil, err
	}
	return src.Read(p.Name, root)
}

func (p Part) BenchCandidates(cs []map[string]any) []bench.Candidate {
	var out []bench.Candidate
	for i, c := range p.Candidates {
		if c.Footprint == "" {
			continue
		}
		b := bench.Candidate{Index: i, Calls: make([]func(), len(cs))}
		for j, k := range cs {
			in := c.Input(k)
			b.Calls[j] = func() { c.Run(in) }
		}
		out = append(out, b)
	}
	return out
}

func (p Part) Passes(c Candidate, in any, k map[string]any, echo []string) (pass bool) {
	defer func() {
		if recover() != nil {
			pass = false
		}
	}()
	if p.Check != nil {
		return p.Check(c.Run(in), k)
	}
	return casejson.Matches(c.Run(in), k, p.Input, echo)
}

func rows(out any) []string {
	var grid [][]bool
	switch o := out.(type) {
	case *ops.Linear:
		b := make([]byte, len(o.Bars))
		for i, v := range o.Bars {
			b[i] = '0' + v
		}
		return []string{string(b)}
	case *ops.Matrix:
		return ops.MatrixResult("", o, "").Modules
	case barcode.Barcode:
		r := o.Bounds()
		grid = make([][]bool, r.Dy())
		for y := range grid {
			grid[y] = make([]bool, r.Dx())
			for x := range grid[y] {
				c, _, _, _ := o.At(r.Min.X+x, r.Min.Y+y).RGBA()
				grid[y][x] = c < 0x8000
			}
		}
	case *gozxing.BitMatrix:
		grid = make([][]bool, o.GetHeight())
		for y := range grid {
			grid[y] = make([]bool, o.GetWidth())
			for x := range grid[y] {
				grid[y][x] = o.Get(x, y)
			}
		}
	case [][]bool:
		grid = o
	case [][]byte:
		grid = make([][]bool, len(o))
		for y, r := range o {
			grid[y] = make([]bool, len(r))
			for x, v := range r {
				grid[y][x] = v == 1
			}
		}
	}
	out2 := make([]string, len(grid))
	for y, r := range grid {
		b := make([]byte, len(r))
		for x, v := range r {
			b[x] = '0'
			if v {
				b[x] = '1'
			}
		}
		out2[y] = string(b)
	}
	return out2
}

// checkLinear reads a candidate's first row of modules with the readers of gozxing
// v0.1.2-0.20250720151325-95e256b768ac, which share no code with its writers,
// and compares the data with the case's.
func checkLinear(got any, k map[string]any) bool {
	r := rows(got)
	if len(r) == 0 {
		return false
	}
	in := value.LinearOf(k)
	return decodeLinear(in.Symbology, r[0]) == in.Data
}

// checkMatrix reads the symbol back (gozxing v0.1.2-0.20250720151325-95e256b768ac, or the PDF417 reader in pdf417decode.go) and compares it with the value,
// GS1 data with its element string.
func checkMatrix(got any, k map[string]any) bool {
	r := rows(got)
	if len(r) == 0 {
		return false
	}
	in := value.MatrixOf(k)
	want := in.Value
	if strings.HasPrefix(in.Symbology, "gs1-") {
		want = gs1.ElementString(want)
	}
	return decodeMatrix(in.Symbology, strings.Join(r, "\n")) == want
}

// zxing-cpp 3.2.1 and gozxing read no Han Xin Code: the modules must be the case's, which are Zint's (tests/sources/zint-encode-matrix.json).
func checkHanXin(got any, k map[string]any) bool {
	want, _ := k["modules"].([]any)
	r := rows(got)
	if len(r) != len(want) {
		return false
	}
	for i, w := range want {
		if r[i] != w {
			return false
		}
	}
	return true
}

func checkRead(got any, k map[string]any) bool {
	found, ok := got.([]value.Found)
	if !ok {
		return false
	}
	texts := make([]string, len(found))
	for i, f := range found {
		texts[i] = f.Text
		if strings.NewReplacer("-", "", "_", "", " ", "").Replace(strings.ToLower(f.Format)) == "upce" && len(f.Text) == 8 {
			texts[i] = gs1.UPCEToGTIN13(f.Text)
		}
	}
	want, _ := k["want"].(string)
	if partial, _ := k["partial"].(bool); !partial {
		return readimages.Want(texts) == want
	}
	have := strings.Split(readimages.Want(texts), "\x00")
	for _, w := range strings.Split(want, "\x00") {
		i := slices.Index(have, w)
		if i < 0 {
			return false
		}
		have = slices.Delete(have, i, i+1)
	}
	return true
}
