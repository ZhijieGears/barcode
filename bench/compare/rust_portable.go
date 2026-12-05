//go:build !native

package compare

var readCandidatesWithRust = readCandidates

func rustCandidates(string, uint32) []Candidate { return nil }
