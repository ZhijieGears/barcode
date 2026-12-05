package main

import (
	"bytes"
	"encoding/json"
	"fmt"
	"io"
	"log/slog"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"

	gearkit "github.com/ZhijieGears/gearkit/go"

	"github.com/ZhijieGears/barcode"
)

type entry struct {
	File      string         `json:"file"`
	Operation string         `json:"operation"`
	Params    map[string]any `json:"params"`
	Value     string         `json:"value"`
	Data      string         `json:"data"`
}

func main() {
	dir := os.Args[1]
	h, err := barcode.Handler(barcode.New())
	if err != nil {
		panic(err)
	}
	s := httptest.NewServer(gearkit.Mux(gearkit.Gear{Name: "barcode", Version: "verify", Manifest: barcode.Manifest, Handler: h},
		false, slog.New(slog.NewJSONHandler(io.Discard, nil))))
	defer s.Close()
	paths := map[string]string{"encodeLinear": "/linear/encode"}
	files, _ := filepath.Glob(filepath.Join("..", "tests", "cases", "*.json"))
	var list []entry
	for _, path := range files {
		raw, _ := os.ReadFile(path)
		var f struct {
			Operation string `json:"operation"`
			Cases     []struct {
				Params map[string]any `json:"params"`
				Value  string         `json:"value"`
				Valid  bool           `json:"valid"`
				Data   string         `json:"data"`
			} `json:"cases"`
		}
		if err := json.Unmarshal(raw, &f); err != nil {
			panic(err)
		}
		for _, c := range f.Cases {
			if !c.Valid {
				continue
			}
			req := map[string]any{}
			for k, v := range c.Params {
				req[k] = v
			}
			req["values"] = []string{c.Value}
			req["render"] = map[string]any{"formats": []string{"png"}, "module_px": 3}
			b, _ := json.Marshal(req)
			resp, err := http.Post(s.URL+paths[f.Operation], "application/json", bytes.NewReader(b))
			if err != nil {
				panic(err)
			}
			var out struct {
				Results []struct {
					PNG []byte `json:"png"`
				} `json:"results"`
			}
			if err := json.NewDecoder(resp.Body).Decode(&out); err != nil {
				panic(err)
			}
			_ = resp.Body.Close()
			name := fmt.Sprintf("%04d.png", len(list))
			if err := os.WriteFile(filepath.Join(dir, name), out.Results[0].PNG, 0o600); err != nil {
				panic(err)
			}
			list = append(list, entry{name, f.Operation, c.Params, c.Value, c.Data})
		}
	}
	b, _ := json.MarshalIndent(list, "", " ")
	if err := os.WriteFile(filepath.Join(dir, "list.json"), b, 0o600); err != nil {
		panic(err)
	}
}
