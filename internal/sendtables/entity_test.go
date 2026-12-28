package sendtables

import "testing"

func TestEntityReentry(t *testing.T) {
	p := NewParser()
	p.classesById[1] = &ServerClass{classId: 1, name: pawn, serializer: newSerializer(pawn)}
	var fields bitsOut
	fields.op(39) // FieldPathEncodeFinish, no changed fields.
	create := func(serial int32) *Entity {
		r := newReader(fields.out)
		defer r.release()
		p.readCreation(r, 5, serial, 1)
		return p.entities[5]
	}

	original := create(7)
	previous := original.state
	if current := create(7); current != original || current.state == previous {
		t.Fatal("reentry must keep the active entity and rebuild its field state")
	}
	original.active = false
	replacement := create(7)
	if replacement == original || !replacement.active {
		t.Fatal("a deleted entity cannot be reused")
	}
	if current := create(8); current == replacement || resolve(p, 7<<14|5) != nil || resolve(p, 8<<14|5) != current {
		t.Fatal("an old handle must not resolve after the slot changes serial number")
	}
}
