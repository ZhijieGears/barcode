// Package datamatrix compiles the datamatrix sources of zxing-cpp 3.2.1 (https://github.com/zxing-cpp/zxing-cpp/tree/v3.2.1/core/src/datamatrix)
// through cgo; package zxingcpp links them.
package datamatrix

// #cgo CXXFLAGS: -std=c++20 -O2 -w -DZXING_INTERNAL -DZXING_C_API -I${SRCDIR}/..
import "C"
