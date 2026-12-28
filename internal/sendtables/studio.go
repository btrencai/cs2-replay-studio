package sendtables

import (
	"crypto/sha256"
	"fmt"
	"sort"
	"strconv"
	"strings"
	"sync"
)

// Slot keys the inventory by the side at the time of this packet.
type Slot struct{ Team, Item int }

const Knife = 42
const Gloves = 5030

type Decal struct {
	Slot     int     `json:"slot"`
	ID       int     `json:"id"`
	Wear     float32 `json:"wear"`
	Rotation float32 `json:"rotation"`
}

type Selection struct {
	Kit, Seed, Body int
	Wear            float32
	Model           int
	Resource        uint64
	Subclass        uint32
	Stickers        []Decal // nil preserves all sticker attributes, [] explicitly removes them.
}

type Player struct {
	Own  map[int][]int `json:"own"`
	ID   string        `json:"id"`
	Name string        `json:"name"`
}

type structure struct {
	End, Frames, Full, Entities, Packets, Lengths int
	Headers                                       [32]byte
}

type Replay struct {
	Map       string   `json:"map"`
	Patch     int      `json:"patch"`
	Key       string   `json:"key"`
	Players   []Player `json:"players"`
	layout    structure
	baselines map[string]int
	drops     map[dropKey]bool
}

type dropKey struct{ Packet, Ent int }
type inventory struct {
	name string
	own  map[Slot]bool
}

type review struct {
	packet, ent int
	changes     changes
}

var (
	gate       sync.Mutex
	src        *Replay
	shape      structure
	me         int
	actors     map[int]*inventory
	loose      map[[2]int]dropKey
	assertions []review
	checkIndex int
	report     func(int)
)

func clearContext() {
	spans = nil
	pathsNow = nil
	netReader = nil
	tick, kind, endEntBits = 0, 0, 0
	checkedLengths, nPackets = 0, 0
	checkedHeaders = 0
	changedAny = false
	hands = map[*Entity]int{}
	playing = map[*Entity]Selection{}
	awaitingClear = map[*Entity]bool{}
	headerSum = sha256.New()
	shape = structure{}
	checkIndex = 0
}

func releaseContext() {
	clearContext()
	actors = nil
	loose = nil
	src = nil
	assertions = nil
	me = 0
	palette = nil
	hands = nil
	report = nil
	gate.Unlock()
}

func pawnOwner(p *Parser, e *Entity) int {
	if ctrl := resolve(p, e.num("m_hDefaultController")); ctrl != nil && ctrl.class.name == ctl && resolve(p, ctrl.num("m_hPlayerPawn")) == e {
		return ctrl.num("m_steamID")
	}
	return 0
}

func observe(d *deltaLog, p *Parser) {
	e := d.e

	var id, user int
	if e.class.name == pawn {
		user = pawnOwner(p, e)
		id = Gloves
	} else {
		id = e.num(def)
		user = who(p, e)
		if kind != 13 {
			key := [2]int{e.ID(), int(e.serial)}
			if d.created {
				delete(loose, key)
			}
			if user <= 0 {
				if _, ok := loose[key]; !ok && !d.created && nvec(e, attrW) == 0 {
					loose[key] = dropKey{nPackets, e.ID()}
				}
			} else if drop, ok := loose[key]; ok {
				src.drops[drop] = true
				delete(loose, key)
			}
		}
	}
	if user <= 0 || id <= 0 {
		return
	}
	a := actors[user]
	if a == nil {
		a = &inventory{own: map[Slot]bool{}}
		actors[user] = a
	}

	if team := side(p, e); (team == 2 || team == 3) && (e.class.name == pawn || original(e) == user) {
		a.own[Slot{team, id}] = true
	}
	if a.name == "" {
		owner := e
		if e.class.name != pawn {
			owner = resolve(p, e.num("m_hOwnerEntity"))
		}
		if owner != nil {
			field := "m_hController"
			if e.class.name == pawn {
				field = "m_hDefaultController"
			}
			if ctrl := resolve(p, owner.num(field)); ctrl != nil {
				n, _ := ctrl.readProp("m_iszPlayerName").(string)
				a.name = strings.TrimSpace(strings.ToValidUTF8(n, ""))
			}
		}
	}
}

func Inspect(input []byte, progress func(int)) (out *Replay, err error) {
	gate.Lock()
	defer releaseContext()
	defer func() {
		if x := recover(); x != nil {
			out = nil
			err = fmt.Errorf("无法解析此回放（tick %d）。%v", tick, x)
		}
	}()
	clearContext()
	actors = map[int]*inventory{}
	loose = map[[2]int]dropKey{}
	src = &Replay{baselines: map[string]int{}, drops: map[dropKey]bool{}, Key: fmt.Sprintf("%x", sha256.Sum256(input))}
	report = progress
	walk(input, "inspect")
	src.layout = shape
	for id, a := range actors {
		p := Player{ID: strconv.Itoa(id), Name: a.name}
		if p.Name == "" {
			p.Name = p.ID
		}
		p.Own = map[int][]int{2: {}, 3: {}}
		for slot := range a.own {
			p.Own[slot.Team] = append(p.Own[slot.Team], slot.Item)
		}
		sort.Ints(p.Own[2])
		sort.Ints(p.Own[3])
		src.Players = append(src.Players, p)
	}
	sort.Slice(src.Players, func(i, j int) bool {
		a, b := src.Players[i], src.Players[j]
		if a.Name == b.Name {
			return a.ID < b.ID
		}
		return strings.ToLower(a.Name) < strings.ToLower(b.Name)
	})
	if len(src.Players) == 0 {
		return nil, fmt.Errorf("没有找到可识别的真人玩家，请使用完整的 CS2 比赛回放。")
	}
	return src, nil
}

// In addition to comparing the packet headers, decode every changed field from the completed file.
func auditChanges(p *Parser) {
	for checkIndex < len(assertions) && assertions[checkIndex].packet == nPackets {
		a := assertions[checkIndex]
		checkIndex++
		e := p.entities[int32(a.ent)]
		if e == nil {
			panic("回读时缺少实体")
		}
		for field, want := range a.changes {
			var got int
			if field == attrG || field == attrW {
				got = nvec(e, field)
			} else if want.encoding == 'f' {
				got = asBits(e.readProp(field))
			} else {
				got = e.num(field)
			}
			if got != want.v {
				panic(fmt.Sprintf("回读数值不同 %d %s (%d/%d)", a.ent, field, got, want.v))
			}
		}
	}
}

func ExportReplay(in []byte, info *Replay, player string, ed map[Slot]Selection, progress func(int)) (data []byte, err error) {
	gate.Lock()
	defer releaseContext()
	defer func() {
		if x := recover(); x != nil {
			err = fmt.Errorf("回放校验失败（tick %d），未写入文件。%v", tick, x)
			data = nil
		}
	}()
	clearContext()
	if info == nil || fmt.Sprintf("%x", sha256.Sum256(in)) != info.Key {
		return nil, fmt.Errorf("当前回放已改变，请重新导入。")
	}
	me, err = strconv.Atoi(player)
	if err != nil || me <= 0 || len(ed) == 0 {
		return nil, fmt.Errorf("请选择玩家和装备。")
	}
	src = info
	palette = ed
	progress(1)
	data = walk(in, "write")
	if !changedAny {
		panic("本场未找到所选阵营的自有装备。捡来的武器不会修改。")
	}
	progress(2)
	clearContext()
	walk(data, "layout")
	if shape != info.layout || checkIndex != len(assertions) {
		panic("回放结构、实体顺序或涂装回读校验未通过。")
	}
	progress(3)
	return data, nil
}
