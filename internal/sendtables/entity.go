// Package sendtables decodes and rewrites Source 2 entity updates for CS2 demos.
package sendtables

import "replaystudio/internal/msg"

type Entity struct {
	index   int32
	serial  int32
	class   *ServerClass
	active  bool
	state   *fieldState
	fpCache map[string]*fieldPath
	fpNoop  map[string]bool
	// A polymorphic field may select a different serializer per entity.
	polySerializers []*serializer
	budgetSlots     int64
}

func (e *Entity) ID() int { return int(e.index) }

func (e *Entity) applyPolyUpdate(pu *polyUpdate) {
	if e.polySerializers[pu.id] != pu.ser {
		e.polySerializers[pu.id] = pu.ser
		clear(e.fpCache)
		clear(e.fpNoop)
	}
}

// fieldPathFor returns the field path of the property name under the entity's active polymorphic types,
// nil if the name doesn't resolve. Both answers are cached (fpCache, fpNoop) until the active types change.
// The path returned is the cached one, it must not be modified or released.
func (e *Entity) fieldPathFor(name string) *fieldPath {
	if fp, ok := e.fpCache[name]; ok {
		return fp
	}

	if e.fpNoop[name] {
		return nil
	}

	fp := newFieldPath()
	if !e.class.getFieldPathForName(fp, name, e.polySerializers) {
		e.fpNoop[name] = true

		fp.release()

		return nil
	}

	e.fpCache[name] = fp

	return fp
}

//nolint:gocognit,funlen
func (e *Entity) readFields(r *reader, paths *[]*fieldPath, budget *entityBudget) {
	if len(e.polySerializers) < e.class.polyCount {
		e.growPolySerializers(budget)
	}

	startBit := bpos(r)
	n := readFieldPaths(r, paths)
	tracing := tap(r, e, startBit, (*paths)[:n])

	for _, fp := range (*paths)[:n] {
		decoder, updateCollection := e.class.serializer.getDecoderAndCollection(fp, 0, e.polySerializers)

		if decoder == nil {
			// A sub-field update under a polymorphic pointer that has no active
			// serializer. Field paths are emitted in ascending order, so the
			// pointer's own update (which selects the type) always precedes its
			// sub-fields within an entity's stream — reaching this means the
			// tracked per-entity type has desynced from the encoder's. Fail
			// loudly instead of skipping the value bits and misreading the
			// rest of the packet.
			_panicf("no serializer for polymorphic pointer at field path %v: corrupt or desynced demo bitstream", fp.path[:fp.last+1])
		}

		pre := bpos(r)
		val := decoder(r)
		if tracing {
			capture(e, fp, pre, bpos(r))
		}

		// Intercept polymorphic pointer base updates: store the newly selected
		// serializer per entity and convert to a bool for entity state storage.
		if pu, ok := val.(*polyUpdate); ok {
			e.applyPolyUpdate(pu)

			val = pu.ser != nil
		}

		if updateCollection { //nolint:nestif
			newLen := val.(uint64)
			if newLen > maxFieldIndex {
				_panicf("variable collection size %d out of range [0, %d] (path %v): corrupt or desynced demo bitstream", newLen, maxFieldIndex, fp.path[:fp.last+1])
			}

			// Retrieve the *fieldState pointer stored on the first update.
			// We store a pointer so we can resize in place on subsequent updates
			// without allocating a new fieldState each time.
			fs, _ := e.state.get(fp).(*fieldState)

			if fs == nil {
				// First update: allocate once and store the pointer.
				// Without headroom, growing reallocates with doubling capacity (see below).
				initCap := max(int(newLen), 8)

				budget.spendState(e, initCap, 0, fp)

				fs = &fieldState{state: make([]any, newLen, initCap)}

				// fs is stored: there's no *fieldState at fp yet
				if allocated, freed := e.state.set(fp, fs); allocated > 0 {
					budget.spendState(e, allocated, freed, fp)
				}
			} else {
				// Subsequent updates: resize the existing slice in place.
				curLen := uint64(len(fs.state))
				if newLen < curLen {
					// the nested field states of the removed elements are dropped
					budget.release(e, slotsOf(fs.state[newLen:curLen]))

					clear(fs.state[newLen:curLen])
					fs.state = fs.state[:newLen]
				} else if newLen > curLen {
					if newLen <= uint64(cap(fs.state)) {
						fs.state = fs.state[:newLen]
					} else {
						// Exponential growth to avoid repeated reallocations.
						newCap := grownCap(cap(fs.state), int(newLen))

						budget.spendState(e, newCap, cap(fs.state), fp)

						newState := make([]any, newLen, newCap)
						copy(newState, fs.state)
						fs.state = newState
					}
				}
			}

		} else if allocated, freed := e.state.set(fp, val); allocated > 0 {
			budget.spendState(e, allocated, freed, fp)
		}

	}
	if r == netReader {
		spans = append(spans, fieldSpan{e.ID(), startBit, bpos(r) - startBit})
	}
}

// growPolySerializers grows e.polySerializers to the polyCount of its class,
// which grows if the class's serializer is replaced by one with more polymorphic fields (see Parser.ParsePacket()).
// The live budget is charged for the added slots, the allocated budget for the new slice.
func (e *Entity) growPolySerializers(budget *entityBudget) {
	allocated, freed := polySerializersSlots(e.class.polyCount), polySerializersSlots(len(e.polySerializers))

	if exceeded := budget.spendSlots(e, allocated, freed); exceeded != "" {
		_panicf("entities exceed the budget of %s per byte of entity data (class %d): corrupt demo", exceeded, e.class.classId)
	}

	ps := make([]*serializer, e.class.polyCount)
	copy(ps, e.polySerializers)
	e.polySerializers = ps
}

// entityBudget bounds entity decoding relative to the size of the entity data read so far
// (the bytes of the PacketEntities messages, see credit()),
// so a few bits of corrupt or crafted entity data can't make the parser allocate GBs or run for minutes.
// It has two parts, each bounded by base + perByte * (entity data bytes):
//
//   - live: the memory of the entities in Parser.entities, in state slots (16 bytes):
//     the capacity of their state (see fieldState.slots()), plus entityFixedSlots and the polySerializers of each entity.
//     Slices that are replaced by larger ones and nested states that are dropped (shrinking collections) are credited back,
//     so an entity's charge (Entity.budgetSlots) is what it holds.
//     It's refunded when an entity is dropped from Parser.entities (a new entity is created at its index),
//     so entity churn doesn't add up over long demos. Destroyed entities keep their state and stay in
//     Parser.entities until their index is reused, so they're still charged.
//   - work: what was decoded and allocated in total, never refunded - the instance baselines (in bytes)
//     and the allocated slots (the capacity of every allocation charged to live). It bounds the CPU time:
//     re-creating an entity at the same index costs a few bytes of entity data,
//     but can decode a large baseline and allocate a lot of state each time.
//
// The limits are far above what real demos need, see the constants.
type entityBudget struct {
	liveSlots      int64
	allocatedSlots int64
	baselineBytes  int64

	maxLiveSlots      int64
	maxAllocatedSlots int64
	maxBaselineBytes  int64
}

// The limits, measured across 50 real demos (2023-2026, incl. POV, deathmatch and long matches) at every point of the parse.
// The ratios peak at the first entity message (the full snapshot of ~6 KB of entity data), the base covers that:
//   - live: at most 465,768 slots (~7 MiB), at most 7.6 slots per byte (1.3 after 256 KB of entity data).
//   - allocated: at most 10.1 slots per byte (2.4 after 256 KB), 15.2M slots in total (6381816.dem).
//   - baselines: at most 6.3 bytes per byte (1.4 after 256 KB), 8.7 MB in total.
//
// With these constants, every demo stays at least 16.1x (live), 21.1x (allocated) and 33.5x (baselines)
// below the limit at every point of the parse.
const (
	entityBudgetBaseLiveSlots         = 1 << 20 // 16 MiB
	entityBudgetLiveSlotsPerByte      = 64
	entityBudgetBaseAllocatedSlots    = 1 << 20 // 16 MiB
	entityBudgetAllocatedSlotsPerByte = 128
	entityBudgetBaseBaselineBytes     = 4 << 20
	entityBudgetBaselineBytesPerByte  = 64

	// entityFixedSlots is charged for each entity (the Entity, its initial state and maps), in state slots.
	entityFixedSlots = 64

	// entityInitialStateSlots is the capacity of a new entity's state, part of entityFixedSlots.
	// It's credited back when the state grows (see fieldState.set()).
	entityInitialStateSlots = 16
)

func newEntityBudget() entityBudget {
	return entityBudget{
		maxLiveSlots:      entityBudgetBaseLiveSlots,
		maxAllocatedSlots: entityBudgetBaseAllocatedSlots,
		maxBaselineBytes:  entityBudgetBaseBaselineBytes,
	}
}

// credit adds the budget for n bytes of entity data.
func (b *entityBudget) credit(n int) {
	b.maxLiveSlots += int64(n) * entityBudgetLiveSlotsPerByte
	b.maxAllocatedSlots += int64(n) * entityBudgetAllocatedSlotsPerByte
	b.maxBaselineBytes += int64(n) * entityBudgetBaselineBytesPerByte
}

// spendState records that allocated state slots were allocated (or are about to be) for e's update at fp,
// replacing slices with freed slots.
func (b *entityBudget) spendState(e *Entity, allocated, freed int, fp *fieldPath) {
	if exceeded := b.spendSlots(e, allocated, freed); exceeded != "" {
		_panicf("entity state exceeds the budget of %s per byte of entity data (path %v): corrupt or desynced demo bitstream",
			exceeded, fp.path[:fp.last+1])
	}
}

// spendEntity records the allocation of the entity e (see entityFixedSlots), incl. its polySerializers of the given length.
func (b *entityBudget) spendEntity(e *Entity, polySerializers int) {
	if exceeded := b.spendSlots(e, entityFixedSlots+polySerializersSlots(polySerializers), 0); exceeded != "" {
		_panicf("entities exceed the budget of %s per byte of entity data (class %d): corrupt demo", exceeded, e.class.classId)
	}
}

// polySerializersSlots returns the size of a polySerializers slice of length n in state slots (rounded up).
func polySerializersSlots(n int) int {
	return (n + 1) / 2
}

// spendSlots charges the allocated slots to the allocated slots,
// and to e (live) without the freed slots of the slices they replace.
// It returns which of them exceeds the budget, or "".
func (b *entityBudget) spendSlots(e *Entity, allocated, freed int) (exceeded string) {
	e.budgetSlots += int64(allocated - freed)
	b.liveSlots += int64(allocated - freed)
	b.allocatedSlots += int64(allocated)

	switch {
	case b.liveSlots > b.maxLiveSlots:
		return "live slots"
	case b.allocatedSlots > b.maxAllocatedSlots:
		return "allocated slots"
	}

	return ""
}

// release credits n live slots of e that were freed.
func (b *entityBudget) release(e *Entity, n int) {
	e.budgetSlots -= int64(n)
	b.liveSlots -= int64(n)
}

// refund releases the live slots of e, which was dropped from Parser.entities.
func (b *entityBudget) refund(e *Entity) {
	b.liveSlots -= e.budgetSlots
	e.budgetSlots = 0
}

// spendBaseline records that a baseline of n bytes is decoded.
func (b *entityBudget) spendBaseline(n int, classID int32) {
	b.baselineBytes += int64(n)

	if b.baselineBytes > b.maxBaselineBytes {
		_panicf("decoded instance baselines exceed the budget of %d bytes per byte of entity data (class %d): corrupt demo",
			entityBudgetBaselineBytesPerByte, classID)
	}
}

// OnPacketEntities consumes the exact fields covered by the packet's bit-length
// table. Decode failures propagate to Inspect or ExportReplay for recovery.
func (p *Parser) OnPacketEntities(m *msg.CSVCMsg_PacketEntities) {
	if !m.GetLegacyIsDelta() {
		if p.hasFullPacket {
			return
		}
		p.hasFullPacket = true
	}
	r := newReader(m.GetEntityData())
	defer r.release()
	netReader = r
	defer func() { netReader = nil }()
	p.entityBudget.credit(len(m.GetEntityData()))

	index := int32(-1)
	for remaining := m.GetUpdatedEntries(); remaining > 0; remaining-- {
		index += int32(r.readUBitVar()) + 1
		currCmd = r.readBits(2)
		if currCmd == 2 {
			classID := int32(r.readBits(p.classIdSize))
			serial := int32(r.readBits(17))
			r.readVarUint32() // baseline tag
			p.readCreation(r, index, serial, classID)
			continue
		}
		if currCmd == 0 && m.GetHasPvsVisBitsDeprecated() > 0 && r.readBits(2)&1 != 0 {
			continue
		}
		e := p.entities[index]
		if e == nil {
			_panicf("unable to find existing entity %d", index)
		}
		switch currCmd {
		case 0:
			e.active = true
			e.readFields(r, &p.pathCache, &p.entityBudget)
		case 1:
			// Leaving the visibility set keeps all fields and the serial for reentry.
		case 3:
			e.active = false
		}
	}
	endEntBits = bpos(r)
}

// A same-serial reentry retains pointer identity for the equipment tracking maps.
// Both fresh entities and reentries start with a clean state plus the baseline.
func (p *Parser) readCreation(r *reader, index, serial, classID int32) {
	class := p.classesById[classID]
	if class == nil {
		_panicf("unable to find new class %d", classID)
	}
	e := p.entities[index]
	if e != nil {
		p.entityBudget.refund(e)
	}
	if e == nil || !e.active || e.serial != serial || e.class != class {
		e = &Entity{
			index: index, serial: serial, class: class, active: true,
			fpCache: make(map[string]*fieldPath), fpNoop: make(map[string]bool),
		}
		p.entities[index] = e
	} else if class.polyCount > 0 {
		clear(e.fpCache)
		clear(e.fpNoop)
	}
	e.state = &fieldState{state: make([]any, 0, entityInitialStateSlots)}
	e.polySerializers = nil
	if class.polyCount > 0 {
		e.polySerializers = make([]*serializer, class.polyCount)
	}
	p.entityBudget.spendEntity(e, len(e.polySerializers))
	if baseline := p.classBaselines[classID]; baseline != nil {
		p.entityBudget.spendBaseline(len(baseline), classID)
		br := newReader(baseline)
		e.readFields(br, &p.pathCache, &p.entityBudget)
		br.release()
	}
	e.readFields(r, &p.pathCache, &p.entityBudget)
}
