//! Quantized float decoder tests.

use replay_core::schema::QuantizedFloatDecoder;
use replay_core::wire::bits::Reader;

#[test]
fn noscale_when_bitcount_zero_or_32() {
    let q = QuantizedFloatDecoder::new(0, None, None, None).unwrap();
    assert!(q.no_scale);
    assert_eq!(q.bitcount, 32);
    let q = QuantizedFloatDecoder::new(32, None, None, None).unwrap();
    assert!(q.no_scale);
}

#[test]
fn quantized_decodes_min_and_max() {
    // bits=10, low=0, high=100, no flags
    let q = QuantizedFloatDecoder::new(10, None, Some(0.0), Some(100.0)).unwrap();
    assert!(!q.no_scale);
    assert_eq!(q.bitcount, 10);
    // bits all zero -> low
    let data = [0u8; 4];
    let mut r = Reader::new(&data);
    let v = q.decode(&mut r).unwrap();
    assert_eq!(v, 0.0);
    // bits all one -> ~high
    let mut w = replay_core::wire::bits::Writer::new();
    w.put(1023, 10);
    let mut r = Reader::new(&w.out);
    let v = q.decode(&mut r).unwrap();
    assert!((v - 100.0).abs() < 1.0, "got {v}");
}

#[test]
fn quantized_round_trips_quantize() {
    let q = QuantizedFloatDecoder::new(8, None, Some(0.0), Some(1.0)).unwrap();
    let quantized = q.quantize(0.5);
    assert!((quantized - 0.5).abs() < 0.02, "got {quantized}");
}
