package sendtables

const ctl = "CCSPlayerController"
const pawn = "CCSPlayerPawn"
const attrG = "m_EconGloves.m_NetworkedDynamicAttributes.m_Attributes"
const attrW = "m_AttributeManager.m_Item.m_NetworkedDynamicAttributes.m_Attributes"
const mask = "CBodyComponent.m_MeshGroupMask"
const bg = "CBodyComponent.m_nBodyGroupChoices"
const def = "m_iItemDefinitionIndex"
const high = "m_iItemIDHigh"
const low = "m_iItemIDLow"
const acc = "m_iAccountID"
const changed = "m_nEconGlovesChanged"

func resolve(p *Parser, h int) *Entity {
	e := p.entities[int32(h&16383)]
	if h <= 0 || h == 16777215 || e == nil || int(e.serial)&1023 != (h>>14)&1023 {
		return nil
	}
	return e
}

func who(p *Parser, e *Entity) int {
	if e.class.name != pawn {
		e = resolve(p, e.num("m_hOwnerEntity"))
	}
	if e == nil || e.class.name != pawn {
		return 0
	}
	c := resolve(p, e.num("m_hController"))
	if c == nil || c.class.name != ctl {
		return 0
	}
	return c.num("m_steamID")
}

func nvec(e *Entity, name string) int {
	fs, _ := e.readProp(name).(*fieldState)
	if fs == nil {
		return 0
	}
	return len(fs.state)
}
