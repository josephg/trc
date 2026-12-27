// A body is read again when a type turns out to have 128 bits, and once more to see what `unsafe` does with a type that
// nothing tells, that of a `return`. The one forgot about the other, without end.
fn never(n: u8, p: *const u8) -> u128 {
    let mut sum = 0u128;
    let mut add = |v| {
        sum += v;
        sum
    };
    add(5);
    let last = add(u64::MAX as u128);
    if unsafe { *p } == n {
        let _open = if n > 1 { return last } else { return 1 };
    }
    last + 1
}
fn main() {
    println!("{} {} {}", never(1, &1), never(2, &2), never(3, &2));
}
