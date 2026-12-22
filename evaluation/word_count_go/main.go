// The most frequent words of a text.
package main

import (
	"bufio"
	"encoding/json"
	"fmt"
	"os"
	"sort"
	"strings"
	"time"
	"unicode"
)

type Word struct {
	Text  string  `json:"text"`
	Count uint32  `json:"count"`
	Share float64 `json:"share"`
}

// TopWords counts words of letters, digits and inner apostrophes, without regard to ASCII case.
func TopWords(text string, limit int, skip []string) []Word {
	ignored := map[string]bool{}
	for _, s := range skip {
		ignored[s] = true
	}
	counts := map[string]uint32{}
	total := 0
	var b strings.Builder
	flush := func() {
		word := strings.TrimRight(b.String(), "'")
		b.Reset()
		if word == "" || ignored[word] {
			return
		}
		counts[word]++
		total++
	}
	for _, r := range text {
		switch {
		case r >= 'A' && r <= 'Z':
			b.WriteRune(r + 32)
		case unicode.IsLetter(r) || (r >= '0' && r <= '9') || (r == '\'' && b.Len() > 0):
			b.WriteRune(r)
		default:
			flush()
		}
	}
	flush()
	words := []Word{}
	for w, n := range counts {
		words = append(words, Word{w, n, float64(int(float64(n)/float64(total)*1000+0.5)) / 10})
	}
	sort.Slice(words, func(i, j int) bool {
		if words[i].Count != words[j].Count {
			return words[i].Count > words[j].Count
		}
		return words[i].Text < words[j].Text
	})
	if len(words) > limit {
		words = words[:limit]
	}
	return words
}

type args struct {
	text  string
	limit int
	skip  []string
}

func (a *args) UnmarshalJSON(b []byte) error { return json.Unmarshal(b, &[]any{&a.text, &a.limit, &a.skip}) }

func main() {
	in := bufio.NewReaderSize(os.Stdin, 1<<20)
	for {
		line, err := in.ReadBytes('\n')
		if err != nil {
			return
		}
		var q struct {
			Args  *args
			Bench []args
			Reps  int
		}
		if err := json.Unmarshal(line, &q); err != nil {
			panic(err)
		}
		if q.Args != nil {
			out, _ := json.Marshal(TopWords(q.Args.text, q.Args.limit, q.Args.skip))
			fmt.Printf("{\"ok\":%s}\n", out)
			continue
		}
		start := time.Now()
		for r := 0; r < q.Reps; r++ {
			for _, a := range q.Bench {
				TopWords(a.text, a.limit, a.skip)
			}
		}
		fmt.Printf("{\"ns\":%d}\n", time.Since(start).Nanoseconds())
	}
}
