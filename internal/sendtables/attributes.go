package sendtables

import (
	"fmt"
	"math"
	"sort"
)

// Econ attribute data is a union. Sticker IDs and schemas are uint32 bit patterns,
// paint kits / seeds, sticker rotation, and wear are numeric floats.
type itemAttribute struct {
	id            int
	raw, initial  float32
	refund, bonus int
}

func uniformAttribute(id int, x float32) itemAttribute {
	return itemAttribute{id: id, raw: x, initial: x}
}

func readAttributes(e *Entity, path string) []itemAttribute {
	n := nvec(e, path)
	if n > 256 {
		panic("装备属性太多，无法安全修改。")
	}
	out := make([]itemAttribute, n)
	for i := range out {
		pre := fmt.Sprintf("%s.%04d.", path, i)
		id := e.num(pre + "m_iAttributeDefinitionIndex")
		if id < 0 {
			panic("无法读取原有物品属性。")
		}
		x, _ := e.readProp(pre + "m_iRawValue32").(float32)
		y, _ := e.readProp(pre + "m_flInitialValue").(float32)
		out[i] = itemAttribute{id, x, y, e.num(pre + "m_nRefundableCurrency"), max(0, e.num(pre+"m_bSetBonus"))}
	}
	return out
}

func stickerAttribute(id int) bool {
	return id >= 113 && id <= 136 || id >= 278 && id <= 295
}

func decorate(orig []itemAttribute, k Selection) []itemAttribute {
	result := []itemAttribute{uniformAttribute(6, float32(k.Kit)), uniformAttribute(7, float32(k.Seed)), uniformAttribute(8, k.Wear)}
	for _, v := range orig {
		if v.id >= 6 && v.id <= 8 || k.Stickers != nil && stickerAttribute(v.id) {
			continue
		}
		result = append(result, v)
	}
	for _, s := range k.Stickers {
		base := 113 + s.Slot*4
		result = append(result, uniformAttribute(base, math.Float32frombits(uint32(s.ID))))
		if s.Wear != 0 {
			result = append(result, uniformAttribute(base+1, s.Wear))
		}
		if s.Rotation != 0 {
			result = append(result, uniformAttribute(base+3, s.Rotation))
		}
		result = append(result, uniformAttribute(290+s.Slot, math.Float32frombits(uint32(s.Slot))))
	}
	if k.Stickers != nil {
		sort.SliceStable(result, func(i, j int) bool { return result[i].id < result[j].id })
	}
	return result
}

func attributes(c changes, e *Entity, path string, k Selection, on bool) {
	orig := readAttributes(e, path)
	out := orig
	if on {
		out = decorate(orig, k)
	}
	// Write the complete list even on a drop so the client's old stickers cannot
	// leak into the next player's copy of a weapon.
	c.uint(path, len(out))
	for i, a := range out {
		pre := fmt.Sprintf("%s.%04d.", path, i)
		c.uint(pre+"m_iAttributeDefinitionIndex", a.id)
		c.fl(pre+"m_iRawValue32", a.raw)
		c.fl(pre+"m_flInitialValue", a.initial)
		c.sint(pre+"m_nRefundableCurrency", a.refund)
		c.flag(pre+"m_bSetBonus", a.bonus)
	}
}
