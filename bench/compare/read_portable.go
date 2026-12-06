//go:build !native

package compare

func nativeRead(bool, string) []Candidate { return nil }
