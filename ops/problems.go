package ops

import "github.com/ZhijieGears/barcode/gen"

// ogen v1.27.0 generates no constants for an x-extensible-enum.
const (
	ProblemEmpty    gen.ValueProblem = "empty"
	ProblemCharset  gen.ValueProblem = "charset"
	ProblemLength   gen.ValueProblem = "length"
	ProblemChecksum gen.ValueProblem = "checksum"
	ProblemSyntax   gen.ValueProblem = "syntax"
	ProblemCapacity gen.ValueProblem = "capacity"
	ProblemLogo     gen.ValueProblem = "logo"
	ProblemImage    gen.ValueProblem = "image"
	ProblemPixels   gen.ValueProblem = "pixels"
)

var Problems = []gen.ValueProblem{ProblemEmpty, ProblemCharset, ProblemLength, ProblemChecksum, ProblemSyntax, ProblemCapacity, ProblemLogo, ProblemImage, ProblemPixels}

type RequestError struct{ Detail string }

func (e *RequestError) Error() string { return e.Detail }
