package ops

import (
	"slices"
	"testing"
)

// Mixed mode characters by value from 1, ISO/IEC 24778:2008 table 2.
var azMixedChars = []int{' ', 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 27, 28, 29, 30, 31, '@', '\\', '^', '_', '`', '|', '~', 127}

// Punctuation mode characters by value from 6; values 1 to 5 are CR and the pairs CR LF, ". ", ", ", ": ",
// ISO/IEC 24778:2008 table 2.
const azPunctChars = "!\"#$%&'()*+,-./:;<=>?[]{}"

func azValueOf(mode, c int) int {
	switch mode {
	case azUpper:
		if c >= 'A' && c <= 'Z' {
			return c - 'A' + 2
		}
		if c == ' ' {
			return 1
		}
	case azLower:
		if c >= 'a' && c <= 'z' {
			return c - 'a' + 2
		}
		if c == ' ' {
			return 1
		}
	case azDigit:
		switch {
		case c >= '0' && c <= '9':
			return c - '0' + 2
		case c == ' ':
			return 1
		case c == ',':
			return 12
		case c == '.':
			return 13
		}
	case azMixed:
		for i, m := range azMixedChars {
			if m == c {
				return i + 1
			}
		}
	case azPunct:
		if c == '\r' {
			return 1
		}
		for i := 0; i < len(azPunctChars); i++ {
			if int(azPunctChars[i]) == c {
				return i + 6
			}
		}
	}
	return -1
}

// Text compaction values, ISO/IEC 15438:2015 table 3: mixed and punctuation sub-modes.
const (
	pdfMixedChars = "0123456789&\r\t,:#-.$/+%*=^"
	pdfPunctChars = ";<>@[\\]_`~!\r\t,:\n-.$/\"|*()?{}'"
)

func pdfValueOf(sub, c int) int {
	switch sub {
	case pdfAlpha:
		if c >= 'A' && c <= 'Z' {
			return c - 'A'
		}
		if c == ' ' {
			return 26
		}
	case pdfLower:
		if c >= 'a' && c <= 'z' {
			return c - 'a'
		}
		if c == ' ' {
			return 26
		}
	case pdfMixed:
		if c == ' ' {
			return 26
		}
		for i := 0; i < len(pdfMixedChars); i++ {
			if int(pdfMixedChars[i]) == c {
				return i
			}
		}
	case pdfPunct:
		for i := 0; i < len(pdfPunctChars); i++ {
			if int(pdfPunctChars[i]) == c {
				return i
			}
		}
	}
	return -1
}

func TestLookupTablesMatchTheirDefinitions(t *testing.T) {
	for m := range azValues {
		for c := range 256 {
			if got, want := azValue(m, c), azValueOf(m, c); got != want {
				t.Fatalf("Aztec mode %d byte %d: table %d, definition %d", m, c, got, want)
			}
		}
	}
	for sub := range pdfValues {
		for c := range 256 {
			if got, want := pdfValue(sub, c), pdfValueOf(sub, c); got != want {
				t.Fatalf("PDF417 sub-mode %d byte %d: table %d, definition %d", sub, c, got, want)
			}
		}
	}
	for m := range azLatchWidth {
		for to := range azLatchWidth[m] {
			w := 0
			for _, b := range azLatch[m][to] {
				w += b.n
			}
			if azLatchWidth[m][to] != w {
				t.Fatalf("latch %d to %d: table %d, %d bits", m, to, azLatchWidth[m][to], w)
			}
		}
	}
	var symbols []azSymbol
	for l := 1; l <= 4; l++ {
		symbols = append(symbols, azSymbol{compact: true, layers: l})
	}
	for l := 1; l <= 32; l++ {
		symbols = append(symbols, azSymbol{layers: l})
	}
	slices.SortStableFunc(symbols, func(a, b azSymbol) int { return a.side() - b.side() })
	if !slices.Equal(symbols, azSymbols[:]) {
		t.Fatalf("symbols %v, want %v", azSymbols, symbols)
	}
}
