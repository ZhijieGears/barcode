package ops

import "github.com/ZhijieGears/barcode/gen"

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
func predefinedLength(ai2 string) (int, bool) {
	switch ai2 {
	case "00":
		return 20, true
	case "01", "02", "03", "41":
		return 16, true
	case "04":
		return 18, true
	case "11", "12", "13", "14", "15", "16", "17", "18", "19":
		return 8, true
	case "20":
		return 4, true
	case "31", "32", "33", "34", "35", "36":
		return 10, true
	}
	return 0, false
}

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
		n, fixed := predefinedLength(e.ai[:2])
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
