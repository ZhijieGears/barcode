package main

import (
	"encoding/json"
	"fmt"
	"os"

	"github.com/ZhijieGears/barcode/bench/compare"
)

type caseFile struct {
	Operation string           `json:"operation"`
	Note      string           `json:"note"`
	Unchecked []string         `json:"unchecked"`
	Cases     []map[string]any `json:"cases"`
}

func main() {
	if len(os.Args) != 2 {
		fmt.Fprintln(os.Stderr, "usage: readcases FILE")
		os.Exit(2)
	}
	f := caseFile{
		Operation: "read",
		Note: "Made by bench/readcases from symbols the Gear draws (bench/compare/readcases.go); each case expects what " +
			"was drawn. Positions depend on the reader and are not compared here; TestReadPositions checks them.",
		Unchecked: []string{"position"},
	}
	for _, c := range compare.ReadCases() {
		m := map[string]any{"note": c.Note, "value": c.Value, "valid": c.Valid, "problems": c.Problems, "symbols": c.Symbols}
		if c.Symbologies != nil {
			m["params"] = map[string]any{"symbologies": c.Symbologies}
		}
		f.Cases = append(f.Cases, m)
	}
	b, err := json.MarshalIndent(f, "", " ")
	if err == nil {
		err = os.WriteFile(os.Args[1], append(b, '\n'), 0o644)
	}
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}
