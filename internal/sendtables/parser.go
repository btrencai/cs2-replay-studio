package sendtables

import (
	"fmt"
	"math"

	"google.golang.org/protobuf/proto"

	"replaystudio/internal/msg"
)

var pointerTypes = map[string]bool{
	"CBodyComponentDCGBaseAnimating":     true,
	"CBodyComponentBaseAnimating":        true,
	"CBodyComponentBaseAnimatingOverlay": true,
	"CBodyComponentBaseModelEntity":      true,
	"CBodyComponent":                     true,
	"CBodyComponentSkeletonInstance":     true,
	"CBodyComponentPoint":                true,
	"CLightComponent":                    true,
	"CRenderComponent":                   true,
	"CPhysicsComponent":                  true,
}

var itemCounts = map[string]int{
	"MAX_ITEM_STOCKS":             8,
	"MAX_ABILITY_DRAFT_ABILITIES": 48,
}

type Parser struct {
	serializers    map[string]*serializer
	classIdSize    uint32 //nolint:revive
	classBaselines map[int32][]byte
	classesById    map[int32]*ServerClass //nolint:revive
	classesByName  map[string]*ServerClass
	hasFullPacket  bool
	entities       map[int32]*Entity
	pathCache      []*fieldPath

	// nextPolyID is a global counter for assigning unique polySerializerIDs to
	// polymorphic fixed-table fields as they are encountered during ParsePacket.
	// It isn't reset for later schemas: their fields can reference serializers of earlier ones
	// (which keep their IDs), and existing entities keep the slots of earlier IDs,
	// so only globally unique IDs can't collide. See maxPolymorphicFields and maxPolySerializerIDs for the bounds.
	nextPolyID int
	// polyMaxCache memoizes, per serializer, the highest polySerializerID
	// reachable from it. Used to size per-class polySerializers slices.
	// A serializer's fields (and their IDs) don't change after ParsePacket created them, so the cached values stay valid;
	// it's still cleared for each schema, so it doesn't keep the serializers of previous ones alive.
	polyMaxCache map[*serializer]int
	// entityBudget bounds the work of decoding entities, see entityBudget.
	entityBudget entityBudget
}

// Bounds for the polymorphic pointer fields (see Parser.nextPolyID), and thereby the size of an entity's polySerializers slice
// (which is also charged to the entity budget). Real demos have one per schema (m_pGameRules.m_pGameModeRules).
const (
	// maxPolymorphicFields bounds the number of polymorphic fields a schema (ParsePacket()) adds.
	maxPolymorphicFields = 64

	// maxPolySerializerIDs bounds the number of polymorphic fields of all schemas of a demo,
	// so a stream that sends lots of schemas can't grow the polySerializers slices without bound.
	maxPolySerializerIDs = 4096
)

func NewParser() *Parser {
	return &Parser{
		serializers:    make(map[string]*serializer),
		classBaselines: make(map[int32][]byte),
		classesById:    make(map[int32]*ServerClass),
		classesByName:  make(map[string]*ServerClass),
		entities:       make(map[int32]*Entity),
		polyMaxCache:   make(map[*serializer]int),
		entityBudget:   newEntityBudget(),
	}
}

// OnServerInfo processes a CSVCMsg_ServerInfo message.
func (p *Parser) OnServerInfo(m *msg.CSVCMsg_ServerInfo) {
	// This may be needed to parse PacketEntities.
	p.classIdSize = uint32(math.Log(float64(m.GetMaxClasses()))/math.Log(2)) + 1
}

// OnDemoClassInfo processes a CDemoClassInfo message, registering the server-classes.
func (p *Parser) OnDemoClassInfo(m *msg.CDemoClassInfo) {
	for _, c := range m.GetClasses() {
		classId := c.GetClassId() //nolint:revive
		networkName := c.GetNetworkName()

		// Size the per-entity polySerializers slice to the highest polymorphic
		// serializer ID reachable from this class's serializer, so entities of
		// classes without polymorphic fields stay on the shared fast paths.
		polyCount := 0

		if ser := p.serializers[networkName]; ser != nil {
			if maxID := ser.maxPolyID(p.polyMaxCache); maxID >= 0 {
				polyCount = maxID + 1
			}
		}

		class := &ServerClass{
			classId:     classId,
			name:        networkName,
			serializer:  p.serializers[networkName],
			polyCount:   polyCount,
			fpNameCache: &fpNameTreeCache{},
			fpFlatCache: make(map[uint64]string),
		}
		p.classesById[class.classId] = class
		p.classesByName[class.name] = class
	}
}

// SetInstanceBaseline sets the raw instance-baseline data for a serverclass by ID.
func (p *Parser) SetInstanceBaseline(scID int, data []byte) {
	if scID < 0 || scID > math.MaxInt32 {
		panic(fmt.Sprintf("scID %d is out of bounds", scID))
	}

	p.classBaselines[int32(scID)] = data
}

// ParsePacket parses a FlattenedSerializer packet, building the serializer/field model.
//
//nolint:gocognit,funlen
func (p *Parser) ParsePacket(b []byte) error {
	r := newReader(b)
	buf := r.readBytes(r.readVarUint32())
	r.release()

	msg := &msg.CSVCMsg_FlattenedSerializer{}
	if err := proto.Unmarshal(buf, msg); err != nil {
		return err
	}

	// So the cache doesn't keep the serializers of previous schemas alive, see Parser.polyMaxCache.
	clear(p.polyMaxCache)

	firstPolyID := p.nextPolyID

	fields := map[int32]*field{}
	fieldTypes := map[string]*fieldType{}

	// all serializer instances of this message, including ones later shadowed
	// in p.serializers by another version of the same name; they stay reachable
	// through field.serializer/polyTypes and must be re-keyed on renames too
	serializers := make([]*serializer, 0, len(msg.GetSerializers()))

	for _, s := range msg.GetSerializers() {
		serializer := newSerializer(msg.GetSymbols()[s.GetSerializerNameSym()])
		serializers = append(serializers, serializer)

		for _, i := range s.GetFieldsIndex() {
			if _, ok := fields[i]; !ok { //nolint:nestif
				// create a new field
				field := newField(p.serializers, msg, msg.GetFields()[i])

				// find or create a field type
				if _, ok := fieldTypes[field.varType]; !ok {
					fieldTypes[field.varType] = newFieldType(field.varType)
				}

				field.fieldType = fieldTypes[field.varType]

				// find associated serializer
				if field.serializerName != "" {
					field.serializer = p.serializers[field.serializerName]
				}

				// determine field model
				if field.serializer != nil || len(field.polyTypes) > 0 { //nolint:gocritic
					if field.fieldType.pointer || pointerTypes[field.fieldType.baseType] || len(field.polyTypes) > 0 {
						if len(field.polyTypes) > 0 {
							// Every entity of a class with polymorphic fields allocates a slot for each ID,
							// so a corrupt schema with lots of them would allocate a lot per entity.
							if p.nextPolyID-firstPolyID >= maxPolymorphicFields {
								_panicf("more than %d polymorphic fields: corrupt schema", maxPolymorphicFields)
							}

							if p.nextPolyID >= maxPolySerializerIDs {
								_panicf("more than %d polymorphic fields in all schemas: corrupt demo", maxPolySerializerIDs)
							}

							// Assign a unique per-entity slot BEFORE calling setModel,
							// so the closure in setModel captures the correct ID.
							field.polySerializerID = p.nextPolyID
							p.nextPolyID++
						}

						field.setModel(fieldModelFixedTable)
					} else {
						field.setModel(fieldModelVariableTable)
					}
				} else if field.fieldType.count > 0 && field.fieldType.baseType != "char" {
					field.setModel(fieldModelFixedArray)
				} else if field.fieldType.baseType == "CUtlVector" || field.fieldType.baseType == "CNetworkUtlVectorBase" {
					field.setModel(fieldModelVariableArray)
				} else {
					field.setModel(fieldModelSimple)
				}

				// store the field
				fields[i] = field
			}

			// add the field to the serializer
			serializer.addField(fields[i])
		}

		// store the serializer for field reference
		p.serializers[serializer.name] = serializer

		if c, ok := p.classesByName[serializer.name]; ok {
			// The full reachable graph of this serializer is resolved by now
			// (fields can only reference previously parsed serializers), so it's
			// safe to back-patch both the serializer and the poly slot count for
			// classes whose CDemoClassInfo arrived before this FSV packet.
			c.serializer = serializer
			c.polyCount = serializer.maxPolyID(p.polyMaxCache) + 1 // 0 if none
		}
	}

	resolveFieldNameCollisions(serializers)

	return nil
}
