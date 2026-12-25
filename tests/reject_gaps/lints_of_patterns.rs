#![deny(irrefutable_let_patterns, overlapping_range_endpoints, non_contiguous_range_endpoints)]
#![allow(dead_code)]
fn always(x: (u8, u8)) -> u8 {
    if let (a, _) = x { a } else { 0 } //~ ERROR
}
fn never_else(x: u8) -> u8 {
    let y = x else { return 1 }; //~ ERROR
    y
}
fn at_times(x: Option<u8>) -> u8 { if let Some(y) = x { y } else { 0 } }
fn overlap(x: u8) -> u8 {
    match x {
        0..=10 => 1,
        10..=20 => 2, //~ ERROR
        _ => 3,
    }
}
fn gap(x: u8) -> u8 {
    match x {
        0..10 => 1, //~ ERROR
        11..=20 => 2,
        _ => 3,
    }
}
fn next_to(x: u8) -> u8 {
    match x {
        0..10 => 1,
        10..=20 => 2,
        _ => 3,
    }
}
fn main() {}
