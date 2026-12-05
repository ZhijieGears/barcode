package compare

import (
	"fmt"
	"slices"
	"strings"
)

type Candidate struct {
	Name      string
	Prepare   func(in Input) func() any
	Modules   func(out any) string
	Footprint string
}

const Own = "自己写"

type Part struct {
	Name       string
	Inputs     func() []Input
	Candidates []Candidate
}

var Parts = []Part{
	{"Code 128 与 GS1-128", linearInputs("code128", "gs1-128"), linearCandidates},
	{"EAN 与 UPC", linearInputs("ean-13", "upc-a", "ean-8", "upc-e"), linearCandidates},
	{"Code 39", linearInputs("code39", "code39-full-ascii"), linearCandidates},
	{"ITF", linearInputs("itf", "itf-14"), linearCandidates},
	{"QR", matrixInputs("qr", "gs1-qr"), qrCandidates},
	{"Data Matrix", matrixInputs("datamatrix", "gs1-datamatrix"), dataMatrixCandidates},
	{"PDF417", matrixInputs("pdf417"), pdf417Candidates},
	{"Aztec", matrixInputs("aztec", "gs1-aztec"), aztecCandidates},
	{"汉信码", matrixInputs("hanxin"), hanXinCandidates},
	{"清晰图像", clearImages, readCandidatesWithRust},
	{"模糊", blurredImages, readCandidatesWithRust},
	{"倾斜", tiltedImages, readCandidatesWithRust},
	{"反光", glaredImages, readCandidatesWithRust},
	{"一图多码", multiImages, readCandidatesWithRust},
	{"实拍照片", photoImages, readCandidatesWithRust},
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

func BenchPart(name string) string { return strings.ReplaceAll(name, " ", "_") }
