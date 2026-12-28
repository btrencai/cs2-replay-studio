package sendtables

import (
	"encoding/binary"
	"fmt"
	"strconv"
	"strings"

	"github.com/golang/snappy"
	"google.golang.org/protobuf/encoding/protowire"
	"google.golang.org/protobuf/proto"

	"replaystudio/internal/msg"
)

const maxDemoTick = 1 << 30

var tick, kind int
var mode string
var currCmd uint32
var netReader *reader
var endEntBits int

type fieldSpan struct{ id, begin, nbits int }

var spans []fieldSpan
var checkedLengths, nPackets int

func checkSpans(m *msg.CSVCMsg_PacketEntities) {
	nPackets++
	src := m.GetSerializedEntities()
	if len(src) == 0 && len(spans) > 0 {
		panic("该版本缺少实体长度表，目前仅支持带长度表的完整 CS2 回放。")
	}
	i := 0
	for _, sp := range spans {
		if i >= len(src) {
			panic(fmt.Sprintf("missing entry %d, %d boundaries, %d updates", sp.id, len(spans), m.GetUpdatedEntries()))
		}
		val := vi(src, &i)
		if val != sp.nbits {
			panic(fmt.Sprintf("entity %d length mismatch at tick %d: %d != %d", sp.id, tick, sp.nbits, val))
		}
		checkedLengths++
	}
	if i != len(src) {
		panic(fmt.Sprintf("table tail %d bytes for %d entries %d updates", len(src)-i, len(spans), m.GetUpdatedEntries()))
	}
}

func replaceSpans(body, blob []byte) []byte {
	var sizes []byte
	for _, v := range spans {
		sizes = binary.AppendUvarint(sizes, uint64(v.nbits))
	}
	return setPB(setPB(body, 7, blob), 13, sizes)
}

var pathsNow []*deltaLog

type deltaLog struct {
	e       *Entity
	created bool
	start   int
	vals    []vlog
}

type vlog struct {
	fp   fieldPath
	name string
	a, b int
}

func bpos(r *reader) int { return int(r.pos)*8 - int(r.bitCount) }

func tap(r *reader, e *Entity, start int, paths []*fieldPath) bool {
	n := len(paths)
	if r != netReader || mode == "layout" {
		return false
	}
	name := e.class.name
	if name != pawn && name != "CAK47" && name != "CDEagle" && name != "CKnife" && !strings.HasPrefix(name, "CWeapon") {
		return false
	}
	if mode == "inspect" && currCmd == 2 && name != pawn {
		if _, seen := src.baselines[name]; !seen {
			k, _ := e.readProp(attrW + ".0000.m_iRawValue32").(float32)
			src.baselines[name] = int(k)
		}
	}
	if !watch(e, currCmd == 2, paths) {
		return false
	}
	d := &deltaLog{e: e, created: currCmd == 2, start: start}
	pathsNow = append(pathsNow, d)
	// Inventory inspection only needs the final entity, not each original bit range.
	if mode != "write" {
		return false
	}
	d.vals = make([]vlog, 0, n)
	return true
}

func capture(e *Entity, fp *fieldPath, a, b int) {
	d := pathsNow[len(pathsNow)-1]
	f := *fp
	f.path = append([]int(nil), fp.path[:fp.last+1]...)
	d.vals = append(d.vals, vlog{f, e.class.getNameForFieldPath(fp, e.polySerializers), a, b})
}

func (e *Entity) readProp(s string) any {
	fp := e.fieldPathFor(s)
	if fp == nil {
		return nil
	}
	return e.state.get(fp)
}

func (e *Entity) num(s string) int {
	switch v := e.readProp(s).(type) {
	case uint64:
		return int(v)
	case uint32:
		return int(v)
	case int32:
		return int(v)
	case int64:
		return int(v)
	case int:
		return v
	case bool:
		if v {
			return 1
		}
	case nil:
		return -1
	default:
		panic(fmt.Sprintf("%v %T", s, v))
	}
	return 0
}

func chk(e error) {
	if e != nil {
		panic(e)
	}
}

func unpack(b []byte, p proto.Message) { chk(proto.Unmarshal(b, p)) }
func pack(p proto.Message) []byte      { b, e := proto.Marshal(p); chk(e); return b }
func vi(b []byte, k *int) int {
	a, n := binary.Uvarint(b[*k:])
	if n < 1 {
		panic("invalid varint")
	}
	*k += n
	return int(a)
}

func getPB(b []byte, id int) []byte {
	for len(b) > 0 {
		n, t, l := protowire.ConsumeField(b)
		if l <= 0 {
			panic("invalid proto")
		}
		if int(n) == id && t == protowire.BytesType {
			_, _, j := protowire.ConsumeTag(b)
			x, _ := protowire.ConsumeBytes(b[j:])
			return x
		}
		b = b[l:]
	}
	return nil
}

func setPB(b []byte, id int, body []byte) []byte {
	for i := 0; i < len(b); {
		n, t, l := protowire.ConsumeField(b[i:])
		if l <= 0 {
			panic("invalid proto")
		}
		if int(n) == id && t == protowire.BytesType {
			_, _, j := protowire.ConsumeTag(b[i:])
			o := append([]byte(nil), b[:i+j]...)
			o = protowire.AppendBytes(o, body)
			return append(o, b[i+l:]...)
		}
		i += l
	}
	panic("field not found")
}

type stream struct {
	net                *Parser
	server             *msg.CSVCMsg_ServerInfo
	send               []byte
	classes            *msg.CDemoClassInfo
	baselines          map[int][]byte
	frames, ents, full int
}

func (s *stream) readTables(t *msg.CDemoStringTables) {
	for _, tab := range t.GetTables() {
		if tab.GetTableName() == "instancebaseline" {
			for _, item := range tab.GetItems() {
				id, err := strconv.Atoi(item.GetStr())
				if err != nil {
					continue
				}
				v := item.GetData()
				if len(v) == 0 {
					continue
				}
				s.baselines[id] = v
				if s.net != nil {
					s.net.SetInstanceBaseline(id, v)
				}
			}
		}
	}
}

func (s *stream) newParser() *Parser {
	p := NewParser()
	p.OnServerInfo(s.server)
	chk(p.ParsePacket(s.send))
	p.OnDemoClassInfo(s.classes)
	for id, v := range s.baselines {
		p.SetInstanceBaseline(id, v)
	}
	return p
}

func (s *stream) packet(body []byte) []byte {
	data := getPB(body, 3)
	if len(data) == 0 {
		return nil
	}
	r := newReader(data)
	defer r.release()
	var w bitsOut
	prev := 0
	for len(data)*8-bpos(r) >= 14 {
		mt := r.readUBitVar()
		sizeStart := bpos(r)
		size := r.readVarUint32()
		j := bpos(r)
		if int(size)*8+j > len(data)*8 {
			panic(fmt.Sprintf("bad msg %d size %d", mt, size))
		}
		if mt != 40 && mt != 55 && mt != 375 {
			r.readBytes(size)
			continue
		}
		raw := r.readBytes(size)
		var rep []byte
		switch mt {
		case 40:
			if s.server == nil {
				s.server = new(msg.CSVCMsg_ServerInfo)
				unpack(raw, s.server)
			}
		case 55:
			m := new(msg.CSVCMsg_PacketEntities)
			unpack(raw, m)
			if s.net == nil {
				s.net = s.newParser()
			}
			p := s.net
			if kind == 13 {
				p = s.newParser()
				s.full++
			}
			pathsNow = pathsNow[:0]
			endEntBits = -1
			spans = spans[:0]
			p.OnPacketEntities(m)
			checkSpans(m)
			if mode == "layout" || mode == "inspect" {
				verifyLayout(m, p)
			}
			n := len(m.GetEntityData())*8 - endEntBits
			if n < 0 || n > 7 {
				panic(fmt.Sprintf("tail %d bits (%d/%d) d=%t", n, endEntBits, len(m.GetEntityData())*8, m.GetLegacyIsDelta()))
			}
			s.ents += int(m.GetUpdatedEntries())
			if e := process(p, m); e != nil {
				rep = replaceSpans(raw, e)
			}
		case 375:
			if mode == "write" {
				rep = endItems(raw)
			}
		}
		if rep != nil {
			w.span(data, prev, sizeStart)
			w.uvar(len(rep))
			w.span(rep, 0, len(rep)*8)
			prev = bpos(r)
		}
	}
	if prev != 0 {
		w.span(data, prev, bpos(r))
		return setPB(body, 3, w.out)
	}
	return nil
}

func walk(in []byte, task string) []byte {
	var err error
	mode = task
	if len(in) < 17 || string(in[:8]) != "PBDEMS2\x00" {
		panic("请选择 CS2 的 .dem 文件。")
	}
	infoPos := int(binary.LittleEndian.Uint32(in[8:]))
	indexPos := int(binary.LittleEndian.Uint32(in[12:]))
	if infoPos < 16 || infoPos >= len(in) || in[infoPos]&63 != 2 || (indexPos != 0 && (indexPos < 16 || indexPos >= len(in) || in[indexPos]&63 != 15)) {
		panic("文件尾索引不完整，建议重新下载完整比赛。")
	}
	var seenHeader, seenInfo, seenIndex bool
	lastProgress := -1
	s := stream{baselines: map[int][]byte{}}
	// Late-joining classes can inherit all of their cosmetics from instancebaseline.
	// Collect every immutable class baseline before walking the deltas.
	for j := 16; j < len(in); {
		c := vi(in, &j)
		vi(in, &j)
		n := vi(in, &j)
		b := in[j : j+n]
		j += n
		if c&63 != 13 {
			continue
		}
		if c&64 != 0 {
			b, err = decompress(nil, b)
			chk(err)
		}
		tt := new(msg.CDemoStringTables)
		unpack(getPB(b, 1), tt)
		s.readTables(tt)
	}
	var out []byte
	if mode == "write" {
		out = make([]byte, 16, len(in)+1<<20)
		copy(out, in[:16])
	}
	var buf []byte
	for i := 16; i < len(in); {
		pos := i
		cmd := vi(in, &i)
		kind = cmd & 63
		tick = int(int32(vi(in, &i)))
		sz := vi(in, &i)
		body := in[i : i+sz]
		i += sz
		if tick > maxDemoTick || cmd < 0 || cmd > 127 {
			panic("无效的回放帧。")
		}
		if report != nil {
			if percent := i * 100 / len(in); percent > lastProgress {
				report(percent)
				lastProgress = percent
			}
		}
		if kind == 2 {
			if infoPos != pos || seenInfo {
				panic("回放信息偏移错误。")
			}
			seenInfo = true
		}
		if kind == 15 {
			if indexPos != pos || seenIndex {
				panic("回放索引偏移错误。")
			}
			seenIndex = true
		}
		s.frames++
		if cmd&64 != 0 {
			buf, err = decompress(buf, body)
			chk(err)
			body = buf
		}
		var rep []byte
		switch kind {
		case 1:
			if pos != 16 || seenHeader {
				panic("无法识别文件头。")
			}
			seenHeader = true
			h := new(msg.CDemoFileHeader)
			unpack(body, h)
			if mode == "inspect" {
				src.Map = h.GetMapName()
				src.Patch = int(h.GetPatchVersion())
			}
		case 4:
			s.send = append([]byte(nil), getPB(body, 1)...)
		case 5:
			s.classes = new(msg.CDemoClassInfo)
			unpack(body, s.classes)
		case 6:
			tt := new(msg.CDemoStringTables)
			unpack(body, tt)
			s.readTables(tt)
		case 7, 8:
			rep = s.packet(body)
		case 13:
			tt := new(msg.CDemoStringTables)
			unpack(getPB(body, 1), tt)
			s.readTables(tt)
			if n := s.packet(getPB(body, 2)); n != nil {
				rep = setPB(body, 2, n)
			}
		}
		if out != nil {
			if kind == 2 || kind == 15 {
				off := 8
				if kind == 15 {
					off = 12
				}
				if int(binary.LittleEndian.Uint32(in[off:])) != pos {
					panic("unexpected footer")
				}
				binary.LittleEndian.PutUint32(out[off:], uint32(len(out)))
			}
			if rep == nil {
				out = append(out, in[pos:i]...)
			} else {
				if cmd&64 != 0 {
					rep = snappy.Encode(nil, rep)
				}
				out = binary.AppendUvarint(out, uint64(cmd))
				out = binary.AppendUvarint(out, uint64(uint32(tick)))
				out = binary.AppendUvarint(out, uint64(len(rep)))
				out = append(out, rep...)
			}
		}
	}
	if !seenHeader || !seenInfo || (indexPos != 0 && !seenIndex) || s.ents == 0 || nPackets == 0 || checkedLengths == 0 {
		panic("回放不完整或实体长度表校验失败。")
	}
	if mode == "layout" || mode == "inspect" {
		if checkedHeaders != s.ents {
			panic("实体总数不匹配。")
		}
		shape = structure{End: tick, Frames: s.frames, Full: s.full, Entities: s.ents, Packets: nPackets, Lengths: checkedLengths}
		copy(shape.Headers[:], headerSum.Sum(nil))
	}
	return out
}

func decompress(dst, body []byte) ([]byte, error) {
	n, err := snappy.DecodedLen(body)
	if err != nil || n > 96<<20 {
		return nil, fmt.Errorf("回放帧过大或格式不受支持。")
	}
	return snappy.Decode(dst, body)
}

type bitsOut struct {
	out []byte
	pos int
}

func (w *bitsOut) put(x, n int) {
	for n > 0 {
		j := w.pos & 7
		if j == 0 {
			w.out = append(w.out, 0)
		}
		b := min(n, 8-j)
		w.out[w.pos>>3] |= byte((x & ((1 << b) - 1)) << j)
		n -= b
		x >>= b
		w.pos += b
	}
}

func (w *bitsOut) span(data []byte, a, b int) {
	if a > b || b > len(data)*8 {
		panic("invalid slice")
	}
	if a&7 == 0 && w.pos&7 == 0 {
		w.out = append(w.out, data[a/8:b/8]...)
		w.pos += (b/8 - a/8) * 8
		a = b &^ 7
	}
	for a < b {
		n := min(8-(a&7), b-a)
		w.put(int(data[a/8])>>(a&7), n)
		a += n
	}
}

func (w *bitsOut) uvar(x int) {
	if x < 0 {
		panic("negative uvar")
	}
	for x >= 128 {
		w.put(x|128, 8)
		x >>= 7
	}
	w.put(x, 8)
}
