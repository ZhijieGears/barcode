package ops

import "github.com/ZhijieGears/barcode/gen"

// FNC1 stands for the FNC1 character in the data handed to an encoder.
const FNC1 = -1

type element struct{ ai, value string }

func parseBracketed(v string) ([]element, gen.ValueProblem) {
	var out []element
	i := 0
	for i < len(v) {
		if v[i] != '(' {
			return nil, ProblemSyntax
		}
		j := i + 1
		for j < len(v) && v[j] != ')' {
			if !isDigit(v[j]) {
				return nil, ProblemSyntax
			}
			j++
		}
		if j == len(v) || j-i-1 < 2 || j-i-1 > 4 {
			return nil, ProblemSyntax
		}
		e := element{ai: v[i+1 : j]}
		var val []byte
		i = j + 1
		for i < len(v) && v[i] != '(' {
			if v[i] == '\\' && i+1 < len(v) && v[i+1] == '(' {
				i++
			}
			val = append(val, v[i])
			i++
		}
		if len(val) == 0 {
			return nil, ProblemSyntax
		}
		e.value = string(val)
		out = append(out, e)
	}
	if len(out) == 0 {
		return nil, ProblemEmpty
	}
	return out, ""
}

// Element strings with predefined length using AIs, GS1 General Specifications 24.0 figure 7.8.5-2:
// the AI's first two digits and the length of AI plus value.
var predefinedLength = map[string]int{
	"00": 20, "01": 16, "02": 16, "03": 16, "04": 18, "11": 8, "12": 8, "13": 8, "14": 8, "15": 8, "16": 8,
	"17": 8, "18": 8, "19": 8, "20": 4, "31": 10, "32": 10, "33": 10, "34": 10, "35": 10, "36": 10, "41": 16,
}

// gs1Data turns bracketed AI data into the symbols an encoder takes: FNC1 first, then each element, with FNC1
// after each value of an AI without a predefined length except the last. It also gives the element string with
// GS for the separators.
func gs1Data(v string) ([]int, string, gen.ValueProblem) {
	elems, p := parseBracketed(v)
	if p != "" {
		return nil, "", p
	}
	data := []int{FNC1}
	var es []byte
	for k, e := range elems {
		for i := 0; i < len(e.value); i++ {
			if e.value[i] < 0x21 || e.value[i] > 0x7e {
				return nil, "", ProblemCharset
			}
		}
		n, fixed := predefinedLength[e.ai[:2]]
		if fixed && len(e.ai)+len(e.value) != n {
			return nil, "", ProblemLength
		}
		for _, c := range []byte(e.ai + e.value) {
			data = append(data, int(c))
			es = append(es, c)
		}
		if !fixed && k < len(elems)-1 {
			data = append(data, FNC1)
			es = append(es, 0x1d)
		}
	}
	return data, string(es), ""
}

func isDigit(c byte) bool { return c >= '0' && c <= '9' }

func allDigits(s string) bool {
	for i := 0; i < len(s); i++ {
		if !isDigit(s[i]) {
			return false
		}
	}
	return len(s) > 0
}

// gtinCheck is the GS1 modulo 10 check digit of the digits before it (weights 3 and 1 from the right).
func gtinCheck(digits string) byte {
	sum := 0
	for i := len(digits) - 1; i >= 0; i-- {
		d := int(digits[i] - '0')
		if (len(digits)-1-i)%2 == 0 {
			d *= 3
		}
		sum += d
	}
	return byte('0' + (10-sum%10)%10)
}
