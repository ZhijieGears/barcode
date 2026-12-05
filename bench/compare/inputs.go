package compare

import (
	"encoding/json"
	"os"
	"path/filepath"
	"slices"
)

type Input struct {
	Symbology string
	Value     string
	AddCheck  bool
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
