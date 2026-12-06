// Package gs1 holds what the GS1 General Specifications 24.0 define that the read cases (tests/make) and the check of
// the reference vectors (tests/sources) need.
package gs1

import (
	"slices"
	"strings"
)

// UPCEToGTIN13 expands a UPC-E number (number system, six digits, check digit) to the UPC-A number it stands for
// with a leading 0, GS1 General Specifications 24.0 figure 5.2.2.4.2-2.
func UPCEToGTIN13(e string) string {
	d := e[1:7]
	var mfr, item string
	switch d[5] {
	case '0', '1', '2':
		mfr, item = d[0:2]+d[5:6]+"00", "00"+d[2:5]
	case '3':
		mfr, item = d[0:3]+"00", "000"+d[3:5]
	case '4':
		mfr, item = d[0:4]+"0", "0000"+d[4:5]
	default:
		mfr, item = d[0:5], "0000"+d[5:6]
	}
	return "0" + e[0:1] + mfr + item + e[7:8]
}

// GS1 General Specifications 24.0 figure 7.8.5-2: the AIs of predefined length, after whose data no GS follows.
var predefined = []string{
	"00", "01", "02", "03", "04", "11", "12", "13", "14", "15", "16", "17", "18", "19", "20",
	"31", "32", "33", "34", "35", "36", "41",
}

// ElementString is the element string of GS1 data written with its AIs in brackets (GS1 General Specifications 24.0
// section 7.8.5): AI and data, a GS after the data of an AI not of predefined length unless it is the last.
func ElementString(value string) string {
	var parts [][2]string
	for rest := value; rest != ""; {
		ai, after, _ := strings.Cut(rest[1:], ")")
		data, next, found := strings.Cut(after, "(")
		parts = append(parts, [2]string{ai, data})
		rest = ""
		if found {
			rest = "(" + next
		}
	}
	var b strings.Builder
	for i, p := range parts {
		b.WriteString(p[0] + p[1])
		if i < len(parts)-1 && !slices.Contains(predefined, p[0][:2]) {
			b.WriteByte(0x1d)
		}
	}
	return b.String()
}
