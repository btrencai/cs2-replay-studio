package sendtables

import (
	"encoding/binary"
	"fmt"
	"math"
	"slices"
	"sort"
	"strings"
)

type specVal struct {
	encoding byte
	v        int
}

type changes map[string]specVal

func (c changes) uint(s string, x int)   { c[s] = specVal{'u', x} }
func (c changes) sint(s string, x int)   { c[s] = specVal{'s', x} }
func (c changes) fl(s string, x float32) { c[s] = specVal{'f', int(math.Float32bits(x))} }
func (c changes) flag(s string, x int)   { c[s] = specVal{'b', x} }
func (w *bitsOut) sint(x int)            { w.uvar((x << 1) ^ (x >> 63)) }
func (w *bitsOut) small(x int) {
	switch {
	case x < 0:
		panic("bad index")
	case x < 16:
		w.put(x, 6)
	case x < 256:
		w.put(x&15|16, 6)
		w.put(x>>4, 4)
	case x < 4096:
		w.put(x&15|32, 6)
		w.put(x>>4, 8)
	default:
		w.put(x&15|48, 6)
		w.put(x>>4, 28)
	}
}

func (w *bitsOut) fpint(x int) {
	if x < 0 {
		panic("negative path delta")
	}
	for _, n := range []int{2, 4, 10, 17} {
		if x < 1<<n {
			w.put(1, 1)
			w.put(x, n)
			return
		}
		w.put(0, 1)
	}
	w.put(x, 31)
}

var hc [40][2]int

func tree(i int16, v, b int) {
	n := fpHuffNodes[i]
	if n.left == -1 {
		hc[n.value] = [2]int{v, b}
		return
	}
	tree(n.left, v, b+1)
	tree(n.right, v|(1<<b), b+1)
}

func (w *bitsOut) op(o int) {
	if hc[0][1] == 0 {
		tree(0, 0, 0)
	}
	w.put(hc[o][0], hc[o][1])
}

func (w *bitsOut) step(a, b []int) {
	n, m := len(a), len(b)
	l := min(n, m) - 1
	d := b[l] - a[l]
	same := slices.Equal(a[:l], b[:l])
	switch {
	case same && m == n && d > 0:
		if d <= 4 {
			w.op(d - 1)
		} else {
			w.op(4)
			w.fpint(d - 5)
		}
	case same && m > n && d >= 0:
		if m == n+1 && d < 2 {
			x := b[n]
			k := 5 + 2*d
			if x > 0 {
				k++
			}
			w.op(k)
			if x > 0 {
				w.fpint(x)
			}
		} else if m == n+1 && b[n] == 0 {
			w.op(9)
			w.fpint(d)
		} else if m == n+1 && d >= 2 && d < 10 && b[n] > 0 && b[n] <= 8 {
			w.op(11)
			w.put(d-2, 3)
			w.put(b[n]-1, 3)
		} else {
			w.op(25)
			w.small(m - n)
			w.small(d)
			for _, x := range b[n:] {
				w.fpint(x)
			}
		}
	case same && m == 1 && m < n && d > 0:
		switch {
		case d == 1:
			w.op(29)
		case d <= 8:
			w.op(31)
			w.put(d-1, 3)
		case d <= 64:
			w.op(32)
			w.put(d-1, 6)
		default:
			w.op(30)
			w.fpint(d - 1)
		}
	case same && m < n && d > 0:
		if d == 1 {
			w.op(33)
			w.fpint(n - m)
		} else {
			w.op(34)
			w.fpint(n - m)
			w.sint(d)
		}
	case m == n && m > 1 && slices.Equal(a[:n-2], b[:n-2]) && b[n-2] == a[n-2]+1 && d == 0:
		w.op(37)
	default:
		adj := 0
		if m > n {
			w.op(26)
			adj = 1
		} else if m < n {
			w.op(35)
			w.fpint(n - m)
		} else {
			w.op(36)
		}
		for i := 0; i < min(n, m); i++ {
			if a[i] == b[i] {
				w.put(0, 1)
			} else {
				w.put(1, 1)
				w.sint(b[i] - a[i] - adj)
			}
		}
		if m > n {
			w.small(m - n)
			for _, x := range b[n:] {
				w.fpint(x)
			}
		}
	}
}

func (w *bitsOut) writeVal(v specVal) {
	switch v.encoding {
	case 'q':
		for _, b := range binary.AppendUvarint(nil, uint64(v.v)) {
			w.put(int(b), 8)
		}
	case 'u':
		w.uvar(v.v)
	case 's':
		w.sint(v.v)
	case 'f':
		w.put(v.v, 32)
	case 'b':
		w.put(v.v, 1)
	default:
		panic("bad encoding")
	}
}

// Change only the patch's fields. Copy untouched values from the source stream without quantizing.
func (w *bitsOut) replace(d *deltaLog, src []byte, ed changes) int {
	e := d.e
	vals := d.vals
	if len(vals) == 0 {
		panic("unexpected zero fields")
	}
	end := vals[len(vals)-1].b
	// Remove obsolete children when a new sticker list is shorter than the
	// original delta. The input cursor still consumes all original values.
	rebuild := false
	for _, attr := range []string{attrW, attrG} {
		if size, ok := ed[attr]; ok {
			limit := fmt.Sprintf("%s.%04d.", attr, size.v)
			kept := vals[:0]
			for _, v := range vals {
				if strings.HasPrefix(v.name, attr+".") && v.name >= limit {
					rebuild = true
					continue
				}
				kept = append(kept, v)
			}
			vals = kept
		}
	}
	left := map[string]bool{}
	for name := range ed {
		left[name] = true
	}
	for _, v := range vals {
		delete(left, v.name)
	}
	if len(left) == 0 && !rebuild {
		w.span(src, d.start, vals[0].a)
	} else {
		for name := range left {
			fp := e.fieldPathFor(name)
			if fp == nil {
				panic("unknown field " + name)
			}
			if v := e.class.getNameForFieldPath(fp, e.polySerializers); v != name {
				panic(fmt.Sprintf("%s resolved to %s", name, v))
			}
			f := *fp
			f.path = f.path[:f.last+1]
			vals = append(vals, vlog{fp: f, name: name})
		}
		sort.Slice(vals, func(i, j int) bool { return slices.Compare(vals[i].fp.path, vals[j].fp.path) < 0 })
		prev := []int{-1}
		old := w.pos
		var scratch bitsOut
		for _, v := range vals {
			if slices.Compare(v.fp.path, prev) <= 0 {
				panic("duplicate path " + v.name)
			}
			scratch.step(prev, v.fp.path)
			prev = v.fp.path
		}
		scratch.op(39)
		w.span(scratch.out, 0, scratch.pos)
		// Cross-check every path with the stock decoder before using it.
		r := newReader(scratch.out)
		var check []*fieldPath
		n := readFieldPaths(r, &check)
		if n != len(vals) || bpos(r) != w.pos-old {
			panic("field path count")
		}
		for i, v := range vals {
			if !slices.Equal(v.fp.path, check[i].path[:check[i].last+1]) {
				panic("field paths not equal")
			}
			check[i].release()
		}
		r.release()
	}
	for _, v := range vals {
		if rep, ok := ed[v.name]; ok {
			w.writeVal(rep)
		} else {
			if v.b == 0 {
				panic("no original bits")
			}
			w.span(src, v.a, v.b)
		}
	}
	return end
}
