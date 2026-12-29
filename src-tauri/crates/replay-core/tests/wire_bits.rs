//! Stage 2 wire-level tests: bit reader/writer semantics, varints,
//! protobuf field lookup/replace, snappy.

use replay_core::wire::bits::{Reader, Writer};
use replay_core::wire::protobuf::{get_pb, read_varint, set_pb};
use replay_core::wire::snappy;

#[test]
fn bit_reader_reads_lsb_first_and_reports_overrun() {
    // bits LSB-first: 1,0,1,0,1,1,0,1 | 1,1,0,0,0,0,0,0
    let data = [0b1011_0101u8, 0b0000_0011];
    let mut r = Reader::new(&data);
    assert_eq!(r.read_bits(1).unwrap(), 1);
    assert_eq!(r.read_bits(3).unwrap(), 0b010);
    assert_eq!(r.bit_pos(), 4);
    assert_eq!(r.read_bits(4).unwrap(), 0b1011);
    assert_eq!(r.bit_pos(), 8);
    assert_eq!(r.read_bits(8).unwrap(), 3);
    assert_eq!(r.bit_pos(), 16);
    assert!(r.read_bits(1).is_err());
}

#[test]
fn bit_reader_crosses_bytes_unaligned() {
    // 0xAA = 1010_1010, 0x55 = 0101_0101 (MSB conventional)
    let data = [0xAAu8, 0x55];
    let mut r = Reader::new(&data);
    // LSB-first: bit0=0,bit1=1,bit2=0,bit3=1,...
    assert_eq!(r.read_bits(2).unwrap(), 0b10);
    assert_eq!(r.read_bits(6).unwrap(), 0b101010); // bits 2..7
    assert_eq!(r.bit_pos(), 8);
    assert_eq!(r.read_bits(8).unwrap(), 0x55);
}

#[test]
fn bit_reader_boolean_and_peak_skip() {
    let data = [0b0000_0001u8];
    let mut r = Reader::new(&data);
    assert!(r.read_boolean().unwrap());
    assert!(!r.read_boolean().unwrap());

    let d2 = [0b0000_1100u8];
    let mut r2 = Reader::new(&d2);
    // peek_bits does not consume
    let v = r2.peek_bits(4);
    assert_eq!(v, 0b1100);
    r2.skip_bits(2).unwrap();
    assert_eq!(r2.read_bits(2).unwrap(), 0b0011);
}

#[test]
fn varint_u32_and_zigzag() {
    // 300 = 0xAC 0x02
    let mut r = Reader::new(&[0xAC, 0x02]);
    assert_eq!(r.read_var_uint32().unwrap(), 300);

    // zigzag: 1 -> -1, 2 -> 1
    let mut r = Reader::new(&[0x01]);
    assert_eq!(r.read_var_int32().unwrap(), -1);
    let mut r = Reader::new(&[0x02]);
    assert_eq!(r.read_var_int32().unwrap(), 1);
}

#[test]
fn varint_u64_overflow_is_error() {
    // 10 bytes max; the 10th byte must be <= 1
    let bad = [0xFFu8; 10];
    let mut r = Reader::new(&bad);
    assert!(r.read_var_uint64().is_err());
    let good = [0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x01];
    let mut r = Reader::new(&good);
    assert_eq!(r.read_var_uint64().unwrap(), 1u64 << 63);
}

#[test]
fn ubit_var_decodes_like_go() {
    // ret (6 bits) = 0x13 → ret & 0x30 == 0x10 → extension case: readBits(4)<<4
    // Use ext = 0xC so the result is (0x13 & 15) | (0xC << 4) = 0xC3
    let mut w = Writer::new();
    w.put(0x13, 6);
    w.put(0xC, 4);
    let data = w.out.clone();
    let mut r = Reader::new(&data);
    assert_eq!(r.read_ubit_var().unwrap(), 0xC3);
}

#[test]
fn writer_span_copies_bits_and_unaligned() {
    let data = [0b1011_0101u8, 0b0000_0011];
    let mut w = Writer::new();
    w.span(&data, 0, 16).unwrap();
    assert_eq!(w.out, data);
    assert_eq!(w.bit_len(), 16);

    let mut w2 = Writer::new();
    w2.span(&data, 3, 13).unwrap(); // 10 bits starting at bit 3
    assert_eq!(w2.bit_len(), 10);
    let mut r = Reader::new(&w2.out);
    // bits 3..13 of data (LSB-first) → 118
    assert_eq!(r.read_bits(10).unwrap(), 118);
}

#[test]
fn protobuf_get_and_set_round_trip() {
    // message: field 1 varint 5, field 3 bytes "abc", field 7 bytes "xyz"
    let mut b = vec![0x08, 0x05, 0x1A, 3];
    b.extend_from_slice(b"abc");
    b.push(0x3A); // field 7 bytes
    b.push(3);
    b.extend_from_slice(b"xyz");

    assert_eq!(get_pb(&b, 3).unwrap(), b"abc");
    assert_eq!(get_pb(&b, 7).unwrap(), b"xyz");
    assert!(get_pb(&b, 9).is_none());

    let replaced = set_pb(&b, 7, b"hi").unwrap();
    assert_eq!(get_pb(&replaced, 7).unwrap(), b"hi");
    assert_eq!(get_pb(&replaced, 3).unwrap(), b"abc");
    assert!(set_pb(&b, 9, b"x").is_err());
}

#[test]
fn snappy_round_trip_and_limit() {
    let data = b"hello world hello world hello world";
    let c = snappy::compress(data).unwrap();
    assert_eq!(snappy::decompress(&c).unwrap(), data);
    // invalid input is an error, not a panic
    assert!(snappy::decompress(&[0xFF, 0xFF, 0xFF]).is_err());
}

#[test]
fn read_varint_from_slice_advances_cursor() {
    let b = [0xAC, 0x02, 0x7F];
    let mut k = 0;
    assert_eq!(read_varint(&b, &mut k).unwrap(), 300);
    assert_eq!(k, 2);
    assert_eq!(read_varint(&b, &mut k).unwrap(), 0x7F);
    assert_eq!(k, 3);
}
