// A `const` block that is repeated no times has no value, so it may panic.
#![allow(unreachable_code, unused)]
fn get(v: &[u32], i: usize) -> u32 {
    if i >= v.len() {
        let none: [u8; 0] = [const { panic!() }; 0];
        return none.len() as u32;
    }
    v[i]
}
fn main() {
    println!("{} {}", get(&[1, 2], 1), get(&[1, 2], 2));
}
