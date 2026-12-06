package cases

import (
	"fmt"
	"os"
	"path/filepath"
	"slices"

	"github.com/ZhijieGears/barcode/internal/casejson"

	"github.com/ZhijieGears/barcode/bench/adapt/value"
	"github.com/ZhijieGears/barcode/bench/readimages"
)

type Source struct {
	File     string
	Select   func(c map[string]any) bool
	Generate func() []map[string]any
}

func linear(symbologies ...string) Source {
	return Source{File: "encode-linear.json", Select: func(c map[string]any) bool {
		return value.PlainLinear(c) && slices.Contains(symbologies, value.Of(c))
	}}
}

func matrix(symbologies ...string) Source {
	return Source{File: "encode-matrix.json", Select: func(c map[string]any) bool {
		return value.PlainMatrix(c) && slices.Contains(symbologies, value.Of(c))
	}}
}

var Sources = map[string]Source{
	"Code 128 与 GS1-128": linear("code128", "gs1-128"),
	"EAN 与 UPC":          linear("ean-13", "upc-a", "ean-8", "upc-e"),
	"Code 39":            linear("code39", "code39-full-ascii"),
	"ITF":                linear("itf", "itf-14"),
	"QR":                 matrix("qr", "gs1-qr"),
	"Data Matrix":        matrix("datamatrix", "gs1-datamatrix"),
	"PDF417":             matrix("pdf417"),
	"Aztec":              matrix("aztec", "gs1-aztec"),
	"汉信码":                matrix("hanxin"),
	"清晰图像":               {Generate: readimages.Clear},
	"模糊":                 {Generate: readimages.Blurred},
	"倾斜":                 {Generate: readimages.Tilted},
	"反光":                 {Generate: readimages.Glared},
	"一图多码":               {Generate: readimages.Multi},
	"实拍照片":               {Generate: readimages.Photos},
}

func Of(part string) (Source, error) {
	s, ok := Sources[part]
	if !ok {
		return Source{}, fmt.Errorf("no case source for part %q in bench/cases", part)
	}
	return s, nil
}

func (s Source) Read(part, root string) ([]map[string]any, []string, error) {
	var out []map[string]any
	var echo []string
	if s.File != "" {
		b, err := os.ReadFile(filepath.Join(root, "tests", "cases", s.File))
		if err != nil {
			return nil, nil, err
		}
		var f struct {
			Echo  []string         `json:"echo"`
			Cases []map[string]any `json:"cases"`
		}
		if err := casejson.Decode(b, &f); err != nil {
			return nil, nil, fmt.Errorf("%s: %w", s.File, err)
		}
		echo = f.Echo
		for _, c := range f.Cases {
			if s.Select == nil || s.Select(c) {
				out = append(out, c)
			}
		}
	}
	if s.Generate != nil {
		out = append(out, s.Generate()...)
	}
	if len(out) == 0 {
		return nil, nil, fmt.Errorf("%s: no cases selected from the file %q and none generated", part, s.File)
	}
	return out, echo, nil
}
