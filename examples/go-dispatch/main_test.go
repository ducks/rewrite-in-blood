package main

import "testing"

func TestOrder(t *testing.T) {
	if s, ok := dispatch([]byte("1 z\n1 a")); !ok || s != "z\na\n" {
		t.Fatal(s)
	}
	if _, ok := dispatch([]byte("1 z\n2 z")); ok {
		t.Fatal("duplicate")
	}
}
