//! path_write tests: encode a field-path sequence with step+op(39), then read
//! it back with read_field_paths and compare.

use replay_core::entity::field_path::read_field_paths;
use replay_core::entity::path_write::{write_op, write_step};
use replay_core::wire::bits::{Reader, Writer};

fn round_trip(paths: &[Vec<i32>]) -> Vec<Vec<i32>> {
    let mut w = Writer::new();
    let mut prev = vec![-1i32];
    for p in paths {
        write_step(&mut w, &prev, p);
        prev = p.clone();
    }
    write_op(&mut w, 39);
    let mut r = Reader::new(&w.out);
    let mut out = Vec::new();
    let n = read_field_paths(&mut r, &mut out).unwrap();
    assert_eq!(n, paths.len());
    out.iter().take(n).map(|p| p.active().to_vec()).collect()
}

#[test]
fn step_round_trip_simple_paths() {
    let paths = vec![vec![0i32], vec![1], vec![2], vec![5], vec![10]];
    assert_eq!(round_trip(&paths), paths);
}

#[test]
fn step_round_trip_deeper_and_jumps() {
    let paths = vec![
        vec![0i32, 4, 0],
        vec![0, 4, 1],
        vec![0, 5, 0],
        vec![1, 0],
        vec![1, 0, 0],
        vec![1, 0, 0, 1],
        vec![3, 7],
        vec![100],
    ];
    assert_eq!(round_trip(&paths), paths);
}
