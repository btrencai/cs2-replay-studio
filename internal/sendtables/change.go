package sendtables

import (
	"math"
	"strings"

	"replaystudio/internal/msg"
)

func asBits(v any) int { return int(math.Float32bits(v.(float32))) }
func watch(e *Entity, create bool, paths []*fieldPath) bool {
	if len(paths) == 0 {
		return false
	}
	if create || awaitingClear[e] {
		return true
	}
	// Field numbers can change with the patch: use the game's sendtable names.
	for _, fp := range paths {
		name := e.class.getNameForFieldPath(fp, e.polySerializers)
		switch name {
		case "m_iTeamNum", "m_hController", "m_hDefaultController", "m_hOwnerEntity", def, quality, high, low, acc, position,
			"m_iEntityLevel", "m_bInitialized", changed, mask, "m_OriginalOwnerXuidLow", "m_OriginalOwnerXuidHigh",
			"m_nFallbackPaintKit", "m_nFallbackSeed", "m_flFallbackWear", "m_nFallbackStatTrak":
			return true
		}
		if strings.HasPrefix(name, bg) || strings.HasPrefix(name, attrW) || strings.HasPrefix(name, attrG) {
			return true
		}
	}
	return false
}

func process(p *Parser, m *msg.CSVCMsg_PacketEntities) []byte {
	switch mode {
	case "write":
		return applyItems(p, m)
	case "inspect":
		for _, d := range pathsNow {
			observe(d, p)
		}
	case "layout":
		auditChanges(p)
	}
	return nil
}
