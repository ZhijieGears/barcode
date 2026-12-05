package ops

import (
	"os"
	"regexp"
	"slices"
	"strings"
	"testing"
)

func extensibleEnum(t *testing.T, schema string) []string {
	t.Helper()
	b, err := os.ReadFile("../contract/openapi.yaml")
	if err != nil {
		t.Fatal(err)
	}
	s := string(b)
	i := strings.Index(s, "\n    "+schema+":\n")
	if i < 0 {
		t.Fatalf("contract has no schema %s", schema)
	}
	m := regexp.MustCompile(`x-extensible-enum: \[([^\]]*)\]`).FindStringSubmatch(s[i:])
	if m == nil {
		t.Fatalf("schema %s has no x-extensible-enum", schema)
	}
	var out []string
	for _, v := range strings.Split(m[1], ",") {
		out = append(out, strings.TrimSpace(v))
	}
	return out
}

func TestProblemsMatchContract(t *testing.T) {
	var got []string
	for _, p := range Problems {
		got = append(got, string(p))
	}
	if want := extensibleEnum(t, "ValueProblem"); !slices.Equal(got, want) {
		t.Errorf("Problems = %v, contract lists %v", got, want)
	}
}
