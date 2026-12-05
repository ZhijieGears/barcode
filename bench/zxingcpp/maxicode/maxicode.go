//go:build native

// Package maxicode compiles the maxicode sources of zxing-cpp 3.2.1 (https://github.com/zxing-cpp/zxing-cpp/tree/v3.2.1/core/src/maxicode)
// through cgo; package zxingcpp links them.
package maxicode

/*
// zxing-cpp 3.2.1 core, https://github.com/zxing-cpp/zxing-cpp/tree/v3.2.1/core/src/maxicode
#cgo CXXFLAGS: -std=c++20 -O2 -w -DZXING_INTERNAL -DZXING_C_API -I${SRCDIR}/..
*/
import "C"
