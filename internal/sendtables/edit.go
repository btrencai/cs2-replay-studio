package sendtables

import (
	"fmt"
	"math"
	"strings"

	"google.golang.org/protobuf/proto"

	"replaystudio/internal/msg"
)

var palette map[Slot]Selection
var changedAny bool
var playing map[*Entity]Selection
var awaitingClear map[*Entity]bool
var hands map[*Entity]int

const quality = "m_iEntityQuality"
const position = "m_iInventoryPosition"
const teamField = "m_iTeamNum"
const resourceField = "CBodyComponent.m_hModel"
const subclassField = "m_nSubclassID"

func original(e *Entity) int {
	lo, hi := e.num("m_OriginalOwnerXuidLow"), e.num("m_OriginalOwnerXuidHigh")
	if lo < 0 || hi < 0 {
		return 0
	}
	return hi<<32 | lo
}

func side(p *Parser, e *Entity) int {
	if e.class.name != pawn {
		e = resolve(p, e.num("m_hOwnerEntity"))
	}
	if e == nil {
		return 0
	}
	if t := e.num(teamField); t == 2 || t == 3 {
		return t
	}
	if c := resolve(p, e.num("m_hDefaultController")); c != nil {
		return c.num(teamField)
	}
	return 0
}

func isKnife(id int) bool        { return id == 42 || id == 59 || id >= 500 && id < 530 }
func synthetic(team, id int) int { return 4096 + team*128 + id%128 }
func endItems(data []byte) []byte {
	m := new(msg.CCSUsrMsg_EndOfMatchAllPlayersData)
	unpack(data, m)
	done := false
	for _, p := range m.GetAllplayerdata() {
		if p.GetXuid() != uint64(me) {
			continue
		}
		team := int(p.GetTeamnumber())
		for _, it := range p.GetItems() {
			id := int(it.GetDefindex())
			if id >= 5027 && id <= 5035 {
				id = Gloves
			} else if isKnife(id) {
				id = Knife
			}
			k, ok := palette[Slot{team, id}]
			if !ok {
				continue
			}
			if id == Gloves || id == Knife {
				it.Defindex = proto.Uint32(uint32(k.Model))
				it.Rarity = proto.Uint32(6)
				it.Quality = proto.Uint32(3)
				it.Origin = proto.Uint32(4)
				it.Itemid = proto.Uint64(uint64(synthetic(team, id))<<32 | uint64(k.Model))
			}
			it.Paintindex = proto.Uint32(uint32(k.Kit))
			it.Paintwear = proto.Uint32(math.Float32bits(k.Wear))
			it.Paintseed = proto.Uint32(uint32(k.Seed))
			done = true
		}
	}
	if done {
		return pack(m)
	}
	return nil
}

func restoreItem(c changes, e *Entity) {
	for _, f := range []string{high, low, acc} {
		c.uint(f, max(0, e.num(f)))
	}
	c.sint(quality, e.num(quality))
}

func resetMesh(c changes, e *Entity) {
	c[mask] = specVal{'q', e.num(mask)}
	for i := 0; i < nvec(e, bg); i++ {
		f := fmt.Sprintf("%s.%04d", bg, i)
		c.sint(f, e.num(f))
	}
}

func pawnEdit(p *Parser, d *deltaLog, c changes) {
	e := d.e
	team := side(p, e)
	slot := Slot{team, Gloves}
	k, ok := palette[slot]
	old := 0
	if kind != 13 && !d.created {
		old = hands[e]
	}
	if pawnOwner(p, e) != me || !ok {
		if kind != 13 {
			delete(hands, e)
		}
		if old == 0 {
			return
		}
		resetMesh(c, e)
		restoreItem(c, e)
		for _, f := range []string{def, "m_iEntityLevel", position, changed} {
			c.uint(f, max(e.num(f), 0))
		}
		c.flag("m_bInitialized", max(0, e.num("m_bInitialized")))
		attributes(c, e, attrG, k, false)
		return
	}
	if kind != 13 {
		hands[e] = team
	}
	mesh, update := d.created || old != team, d.created || old != team
	for _, v := range d.vals {
		if v.name == mask || strings.HasPrefix(v.name, bg) {
			mesh = true
		}
		switch v.name {
		case def, changed, high, low, acc, "m_bInitialized":
			update = true
		}
		if strings.HasPrefix(v.name, attrG) {
			update = true
		}
	}
	if mesh && (e.num(def) == 0 || e.num(def) == 5028 || e.num(def) == 5029) {
		switch e.num(mask) {
		case 5, 6:
			c.uint(mask, e.num(mask)+4)
			c.sint(bg+".0001", 1)
		case 1:
			c.uint(mask, 2)
			c.sint(bg+".0000", 1)
		case 2, 9, 10, 17, 18, 33, 34:
		default:
			panic(fmt.Sprintf("暂不支持这个角色的手部模型（%d），请保留原手套。", e.num(mask)))
		}
	}
	if update {
		c.uint(def, k.Model)
		c.sint(quality, 3)
		c.uint("m_iEntityLevel", 1)
		c.uint(high, synthetic(team, Gloves))
		c.uint(low, k.Model)
		c.uint(acc, me&0xffffffff)
		c.uint(position, 35)
		c.flag("m_bInitialized", 1)
		attributes(c, e, attrG, k, true)
		c.uint(changed, max(e.num(changed), 1))
		changedAny = true
	}
}

func weaponEdit(p *Parser, d *deltaLog, c changes) {
	e := d.e
	id := e.num(def)
	knife := e.class.name == "CKnife"
	if knife {
		id = Knife
	}
	slot := Slot{side(p, e), id}
	k, enabled := palette[slot]
	// The original account is authoritative, also after picking up a dropped gun.
	// Never infer an owner from the current holder when the XUID is missing.
	active := enabled && original(e) == me && who(p, e) == me
	prev, was := playing[e]
	if kind == 13 || d.created {
		was = false
	}
	if kind != 13 {
		if active {
			playing[e] = k
		} else {
			delete(playing, e)
		}
	}
	if awaitingClear[e] {
		delete(awaitingClear, e)
		if !active && !d.created {
			c.uint(attrW, 0)
			return
		}
	}
	if !active && !was {
		return
	}
	if active {
		changedAny = true
		c.uint(high, synthetic(slot.Team, id))
		c.uint(acc, me&0xffffffff)
		c.uint(low, (int(e.serial)<<14)+e.ID())
		c.sint(quality, 4)
		if knife {
			c.sint(quality, 3)
			c.uint(low, k.Model)
			if e.num(def) != k.Model {
				c.uint(def, k.Model)
				c.uint(subclassField, int(k.Subclass))
				c[resourceField] = specVal{'q', int(k.Resource)}
			}
		} else if k.Body >= 0 {
			c.uint(mask, k.Body+1)
			c.sint(bg+".0000", k.Body)
		}
	} else {
		restoreItem(c, e)
		if knife && e.num(def) != prev.Model {
			c.uint(def, e.num(def))
			c.uint(subclassField, e.num(subclassField))
			c[resourceField] = specVal{'q', e.num(resourceField)}
		} else if !knife && prev.Body >= 0 {
			resetMesh(c, e)
		}
	}
	if !active && nvec(e, attrW) == 0 && who(p, e) == 0 && src.drops[dropKey{nPackets, e.ID()}] {
		attributes(c, e, attrW, Selection{Kit: src.baselines[e.class.name]}, true)
		awaitingClear[e] = true
	} else {
		attributes(c, e, attrW, k, active)
	}
}

func applyItems(p *Parser, m *msg.CSVCMsg_PacketEntities) []byte {
	var w bitsOut
	last := 0
	for _, d := range pathsNow {
		e := d.e
		c := changes{}
		switch e.class.name {
		case pawn:
			pawnEdit(p, d, c)
		default:
			weaponEdit(p, d, c)
		}
		if len(c) == 0 {
			continue
		}
		w.span(m.EntityData, last, d.start)
		before := w.pos
		last = w.replace(d, m.EntityData, c)
		found := false
		for j, sp := range spans {
			if sp.begin != d.start {
				continue
			}
			if sp.id != e.ID() || sp.nbits != last-d.start {
				panic("entity boundary mismatch")
			}
			spans[j].nbits = w.pos - before
			found = true
			break
		}
		if !found {
			panic("missing length")
		}
		assertions = append(assertions, review{nPackets, e.ID(), c})
	}
	if last == 0 {
		return nil
	}
	w.span(m.EntityData, last, endEntBits)
	return w.out
}
