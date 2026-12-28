//! FieldPath Huffman tree and decode table, ported from Go `huffman.go` + `field_path.go`.
//!
//! We build the same tree from the 40-entry op weight table (same internal
//! heap compare: lower weight first, ties broken by higher value first),
//! flatten it pre-order into nodes, build a 10-bit peek LUT.

pub const FPHUFF_BITS: u32 = 10;
pub const FPHUFF_LEAF_MARKER: i16 = -0x8000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HuffNode {
    pub left: i16,
    pub right: i16,
    pub value: i16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HuffLutEntry {
    pub consumed: u32,
    pub node: i16,
}

pub struct FieldPathHuffman {
    pub nodes: Vec<HuffNode>,
    pub lut: Vec<HuffLutEntry>,
}

struct Tree {
    weight: i32,
    value: i32,
    is_leaf: bool,
    left: Option<Box<Tree>>,
    right: Option<Box<Tree>>,
}

fn leaf(weight: i32, value: i32) -> Tree {
    Tree {
        weight,
        value,
        is_leaf: true,
        left: None,
        right: None,
    }
}

/// Build the Huffman tree from frequencies exactly like Go `buildHuffmanTree`.
/// Go uses container/heap; the heap ordering is by (weight asc) then
/// (value desc). A stable min-heap in std is provided by BinaryHeap, but
/// it is a max-heap; we reverse ordering with a wrapper.
fn build_huffman_tree(freqs: &[i32]) -> Tree {
    use std::cmp::Ordering;
    use std::collections::BinaryHeap;

    struct Item {
        weight: i32,
        value: i32,
        id: usize,
        tree: Option<Box<Tree>>,
    }
    impl PartialEq for Item {
        fn eq(&self, other: &Self) -> bool {
            self.weight == other.weight && self.value == other.value && self.id == other.id
        }
    }
    impl Eq for Item {}
    // Reverse so BinaryHeap (max-heap) pops the smallest weight.
    // Match Go's Less: lower weight first; equal weight -> higher value first.
    impl Ord for Item {
        fn cmp(&self, other: &Self) -> Ordering {
            if self.weight != other.weight {
                other.weight.cmp(&self.weight) // smaller weight = greater priority
            } else {
                self.value.cmp(&other.value) // larger value = greater priority
            }
        }
    }
    impl PartialOrd for Item {
        fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
            Some(self.cmp(other))
        }
    }

    let mut heap: BinaryHeap<Item> = BinaryHeap::new();
    for (v, &w) in freqs.iter().enumerate() {
        let w = if w == 0 { 1 } else { w };
        heap.push(Item {
            weight: w,
            value: v as i32,
            id: v,
            tree: Some(Box::new(leaf(w, v as i32))),
        });
    }

    let mut n: i32 = 40;
    let mut next_id = 100000usize;
    while heap.len() > 1 {
        let a = heap.pop().unwrap();
        let b = heap.pop().unwrap();
        let mut node = Tree {
            weight: a.weight + b.weight,
            value: n,
            is_leaf: false,
            left: a.tree,
            right: b.tree,
        };
        // Go's heap.Push puts the node into the heap: huffmanNode{a.Weight()+b.Weight(), n, a, b}
        // `Value()` for an internal node is `n` (the order field).
        node.value = n;
        n += 1;
        heap.push(Item {
            weight: node.weight,
            value: node.value,
            id: next_id,
            tree: Some(Box::new(node)),
        });
        next_id += 1;
    }
    *heap.pop().unwrap().tree.unwrap()
}

fn flatten(t: &Tree, nodes: &mut Vec<HuffNode>) -> i16 {
    let idx = nodes.len() as i16;
    nodes.push(HuffNode::default());
    if t.is_leaf {
        nodes[idx as usize].left = -1;
        nodes[idx as usize].value = t.value as i16;
    } else {
        let l = flatten(t.left.as_ref().unwrap(), nodes);
        let r = flatten(t.right.as_ref().unwrap(), nodes);
        nodes[idx as usize].left = l;
        nodes[idx as usize].right = r;
    }
    idx
}

impl FieldPathHuffman {
    pub fn build(weights: &[i32]) -> Self {
        let tree = build_huffman_tree(weights);
        let mut nodes = Vec::with_capacity(128);
        flatten(&tree, &mut nodes);
        let mut lut = vec![HuffLutEntry::default(); 1 << FPHUFF_BITS];
        build_lut(&nodes, &mut lut);
        Self { nodes, lut }
    }
}

fn build_lut(nodes: &[HuffNode], lut: &mut [HuffLutEntry]) {
    fn fill(nodes: &[HuffNode], lut: &mut [HuffLutEntry], node: i16, depth: u32, code: u32) {
        let n = nodes[node as usize];
        if n.left < 0 {
            let entry = HuffLutEntry {
                consumed: depth,
                node: FPHUFF_LEAF_MARKER | !n.value,
            };
            let shift = FPHUFF_BITS - depth;
            for tail in 0..(1u32 << shift) {
                lut[(code | (tail << depth)) as usize] = entry;
            }
            return;
        }
        if depth == FPHUFF_BITS {
            lut[code as usize] = HuffLutEntry {
                consumed: FPHUFF_BITS,
                node,
            };
            return;
        }
        fill(nodes, lut, n.left, depth + 1, code);
        fill(nodes, lut, n.right, depth + 1, code | (1 << depth));
    }
    fill(nodes, lut, 0, 0, 0);
}
