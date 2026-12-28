package sendtables

import (
	"math"
	"testing"
)

func lookup(t *testing.T, list []itemAttribute, id int) itemAttribute {
	t.Helper()
	for _, a := range list {
		if a.id == id {
			return a
		}
	}
	t.Fatalf("missing attribute %d in %v", id, list)
	return itemAttribute{}
}

func TestReplaceStickerAttributes(t *testing.T) {
	counter := itemAttribute{80, 156, 10, 6, 1}
	old := []itemAttribute{uniformAttribute(6, 44), uniformAttribute(8, .22), counter, uniformAttribute(113, 1), uniformAttribute(291, 1), uniformAttribute(279, .5)}
	k := Selection{Kit: 707, Seed: 417, Wear: .008}
	kept := decorate(old, k)
	if lookup(t, kept, 113) != old[3] || lookup(t, kept, 6).raw != 707 || lookup(t, kept, 291).raw != 1 || len(kept) != 7 {
		t.Fatal(kept)
	}
	k.Stickers = []Decal{}
	cleared := decorate(old, k)
	if len(cleared) != 4 || lookup(t, cleared, 80) != counter {
		t.Fatal(cleared)
	}
	for i := 0; i < 5; i++ {
		k.Stickers = append(k.Stickers, Decal{Slot: i, ID: 4963 + i, Wear: .008, Rotation: -4.5})
	}
	out := decorate(old, k)
	if len(out) != 24 || lookup(t, out, 80) != counter {
		t.Fatal(out)
	}
	for i := 0; i < 5; i++ {
		base := 113 + i*4
		if math.Float32bits(lookup(t, out, base).raw) != uint32(4963+i) || math.Float32bits(lookup(t, out, 290+i).raw) != uint32(i) {
			t.Fatalf("slot %d lost its integer representation", i)
		}
		if lookup(t, out, base+1).initial != .008 || lookup(t, out, base+3).raw != -4.5 {
			t.Fatalf("slot %d lost wear or rotation", i)
		}
	}
	for i := 1; i < len(out); i++ {
		if out[i-1].id >= out[i].id {
			t.Fatal("attribute list is not unique and sorted")
		}
	}
	if old[0].raw != 44 || old[1].raw != .22 {
		t.Fatal("source was modified")
	}
}
