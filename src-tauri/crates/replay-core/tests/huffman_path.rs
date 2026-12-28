//! Huffman field-path table tests (structure only; cross-validation with Go
//! is the next step).

use replay_core::entity::field_path::FIELD_PATH_WEIGHTS;
use replay_core::entity::huffman::{FieldPathHuffman, FPHUFF_BITS};

#[test]
fn huffman_tree_has_40_leaves_and_lut_is_filled() {
    let h = FieldPathHuffman::build(&FIELD_PATH_WEIGHTS);
    let leaves = h.nodes.iter().filter(|n| n.left < 0).count();
    assert_eq!(leaves, FIELD_PATH_WEIGHTS.len(), "one leaf per op");
    assert!(h.nodes.len() > 40);
    // every LUT entry must have consumed >= 1
    assert!(h.lut.iter().all(|e| e.consumed >= 1));
    assert!(h.lut.iter().all(|e| e.consumed <= FPHUFF_BITS));
}

#[test]
fn huffman_lut_entry_count_is_power_of_two() {
    let h = FieldPathHuffman::build(&FIELD_PATH_WEIGHTS);
    assert_eq!(h.lut.len(), 1 << FPHUFF_BITS);
}
