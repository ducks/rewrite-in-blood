package main

import (
	"fmt"
	"io"
	"os"
	"sort"
	"strconv"
	"strings"
)

type record struct {
	stamp uint64
	seq   int
	id    string
}

func dispatch(b []byte) (string, bool) {
	if len(b) > 4096 {
		return "", false
	}
	if len(b) == 0 {
		return "", true
	}
	seen := map[string]bool{}
	rows := []record{}
	for seq, line := range strings.Split(strings.TrimSuffix(string(b), "\n"), "\n") {
		time, id, ok := strings.Cut(line, " ")
		stamp, err := strconv.ParseUint(time, 10, 64)
		if !ok || id == "" || err != nil || stamp > 999999 || seen[id] {
			return "", false
		}
		for _, c := range id {
			if c < 'a' || c > 'z' {
				return "", false
			}
		}
		seen[id] = true
		rows = append(rows, record{stamp, seq, id})
	}
	sort.Slice(rows, func(i, j int) bool {
		a, b := rows[i], rows[j]
		return a.stamp < b.stamp || a.stamp == b.stamp && a.seq < b.seq
	})
	var out strings.Builder
	for _, r := range rows {
		fmt.Fprintln(&out, r.id)
	}
	return out.String(), true
}
func main() {
	data, _ := io.ReadAll(io.LimitReader(os.Stdin, 4097))
	s, ok := dispatch(data)
	if !ok {
		fmt.Fprintln(os.Stderr, "invalid")
		os.Exit(2)
	}
	fmt.Print(s)
}
