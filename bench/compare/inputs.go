package compare

import (
	"encoding/json"
	"image"
	"os"
	"path/filepath"
	"slices"
	"strings"
)

type Input struct {
	Image     *image.Gray
	Partial   bool
	Symbology string
	Value     string
	AddCheck  bool
	ECC       string
	Want      string
}

func root(parts ...string) string { return filepath.Join(append([]string{"..", ".."}, parts...)...) }

type linearCase struct {
	Params struct {
		Symbology string `json:"symbology"`
		AddCheck  bool   `json:"add_check"`
	} `json:"params"`
	Value string `json:"value"`
	Valid bool   `json:"valid"`
	Data  string `json:"data"`
}

func linearInputs(symbologies ...string) func() []Input {
	return func() []Input {
		b, err := os.ReadFile(root("tests", "cases", "encode-linear.json"))
		if err != nil {
			panic(err)
		}
		var f struct {
			Cases []linearCase `json:"cases"`
		}
		if err := json.Unmarshal(b, &f); err != nil {
			panic(err)
		}
		var out []Input
		for _, c := range f.Cases {
			if c.Valid && slices.Contains(symbologies, c.Params.Symbology) {
				out = append(out, Input{Symbology: c.Params.Symbology, Value: c.Value, AddCheck: c.Params.AddCheck, Want: c.Data})
			}
		}
		return out
	}
}

type matrixCase struct {
	Params map[string]any `json:"params"`
	Value  string         `json:"value"`
	Valid  bool           `json:"valid"`
	ECC    string         `json:"ecc"`
}

// matrixInputs are the valid cases that set no option but the error correction level, so that every candidate can
// encode them alike. The level is the request's, else the default: pdf417 the level the case chose by its size,
// aztec 23%.
func matrixInputs(symbologies ...string) func() []Input {
	return func() []Input {
		b, err := os.ReadFile(root("tests", "cases", "encode-matrix.json"))
		if err != nil {
			panic(err)
		}
		var f struct {
			Cases []matrixCase `json:"cases"`
		}
		if err := json.Unmarshal(b, &f); err != nil {
			panic(err)
		}
		var out []Input
		for _, c := range f.Cases {
			sym, _ := c.Params["symbology"].(string)
			if !c.Valid || !slices.Contains(symbologies, sym) {
				continue
			}
			ecc, _ := c.Params["ecc"].(string)
			plain := true
			for k := range c.Params {
				plain = plain && (k == "symbology" || k == "ecc")
			}
			if !plain {
				continue
			}
			if ecc == "" {
				ecc = map[string]string{"qr": "M", "gs1-qr": "M", "hanxin": "L2", "aztec": "23", "gs1-aztec": "23", "pdf417": c.ECC}[sym]
			}
			want := c.Value
			if strings.HasPrefix(sym, "gs1-") {
				want = gs1ElementString(c.Value)
			}
			out = append(out, Input{Symbology: sym, Value: c.Value, ECC: ecc, Want: want})
		}
		return out
	}
}
