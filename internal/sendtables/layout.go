package sendtables

import (
	"crypto/sha256"
	"encoding/binary"
	"fmt"

	"replaystudio/internal/msg"
)

var headerSum = sha256.New()
var checkedHeaders int

// Walk the same entity packet a second time using just the length table,
// with no property/field-path decoder and no assumptions about the cosmetics.
func verifyLayout(m *msg.CSVCMsg_PacketEntities, p *Parser) {
	r := newReader(m.GetEntityData())
	defer r.release()
	b := m.GetSerializedEntities()
	off, i, prev := 0, 0, -1
	var frame []byte
	frame = binary.AppendUvarint(frame, uint64(tick))
	frame = binary.AppendUvarint(frame, uint64(kind))
	frame = binary.AppendUvarint(frame, uint64(m.GetUpdatedEntries()))
	for ent := 0; ent < int(m.GetUpdatedEntries()); ent++ {
		prev += 1 + int(r.readUBitVar())
		cmd := r.readBits(2)
		frame = binary.AppendUvarint(frame, uint64(prev<<2)|uint64(cmd))
		checkedHeaders++
		if cmd&1 == 1 {
			continue
		}
		if cmd == 2 {
			cl := r.readBits(p.classIdSize)
			serial := r.readBits(17)
			base := r.readVarUint32()
			for _, x := range []uint32{cl, serial, base} {
				frame = binary.AppendUvarint(frame, uint64(x))
			}
		} else if m.GetHasPvsVisBitsDeprecated() != 0 && r.readBits(2)&1 != 0 {
			continue
		}
		n := vi(b, &off)
		if n != spans[i].nbits || bpos(r) != spans[i].begin || prev != spans[i].id {
			panic(fmt.Sprintf("invalid boundary tick %d id %d", tick, prev))
		}
		i++
		for n >= 32 {
			r.readBits(32)
			n -= 32
		}
		if n > 0 {
			r.readBits(uint32(n))
		}
	}
	if off != len(b) || bpos(r) != endEntBits || i != len(spans) {
		panic("end offset mismatch")
	}
	headerSum.Write(frame)
}
