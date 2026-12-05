package barcode

import (
	"bytes"
	"encoding/json"
	"fmt"
	"os"
	"path"
)

const ConfigEnv = "BARCODE_CONFIG"

type Config struct {
	Lazy []string `json:"lazy,omitempty"`
}

func ConfigFromEnv() (Config, error) {
	var c Config
	v := os.Getenv(ConfigEnv)
	if v == "" {
		return c, nil
	}
	d := json.NewDecoder(bytes.NewReader([]byte(v)))
	d.DisallowUnknownFields()
	if err := d.Decode(&c); err != nil {
		return c, fmt.Errorf("%s: %w", ConfigEnv, err)
	}
	for _, p := range c.Lazy {
		if _, err := path.Match(p, ""); err != nil {
			return c, fmt.Errorf("%s: lazy pattern %q: %w", ConfigEnv, p, err)
		}
	}
	return c, nil
}

func (c Config) lazy(unit string) bool {
	for _, p := range c.Lazy {
		if ok, _ := path.Match(p, unit); ok {
			return true
		}
	}
	return false
}
