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
	Case      map[string]any `json:"case"`
}

func main() {
	dir := os.Args[1]
	g, err := barcode.New(gearkit.Config{}, "")
	if err != nil {
		panic(err)
	}
	h, err := barcode.Handler(g)
	if err != nil {
		panic(err)
	}
	s := httptest.NewServer(gearkit.Mux(gearkit.Gear{Name: "barcode", Version: "verify", Manifest: barcode.Manifest, Handler: h},
		false, slog.New(slog.NewJSONHandler(io.Discard, nil))))
	defer s.Close()
	paths := map[string]string{"encodeLinear": "/linear/encode", "encodeMatrix": "/matrix/encode"}
	files, _ := filepath.Glob(filepath.Join("..", "tests", "cases", "*.json"))
	var list []entry
	for _, path := range files {
		raw, _ := os.ReadFile(path)
		var f struct {
			Operation string           `json:"operation"`
			Cases     []map[string]any `json:"cases"`
		}
		if err := json.Unmarshal(raw, &f); err != nil {
			panic(err)
		}
		if _, encodes := paths[f.Operation]; !encodes {
			continue
		}
		for _, c := range f.Cases {
			if c["valid"] != true {
				continue
			}
			params, _ := c["params"].(map[string]any)
			req := map[string]any{}
			for k, v := range params {
				req[k] = v
			}
			req["values"] = []any{c["value"]}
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
			list = append(list, entry{name, f.Operation, c})
		}
	}
	b, _ := json.MarshalIndent(list, "", " ")
	if err := os.WriteFile(filepath.Join(dir, "list.json"), b, 0o600); err != nil {
		panic(err)
	}
}
