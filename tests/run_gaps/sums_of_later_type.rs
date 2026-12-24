// Operations on constants before their type is known: they fit it, though not `i32`.
fn main() {
    let a = 100000 * 100000 * 1000 - 1;
    let b: i64 = a;
    let c = &(65536 * 65536 + 1);
    let d: &u64 = c;
    let e = 9223372036854775807 + 1;
    let f: i128 = e;
    let g = (1 << 31) - 1 + (1 << 31);
    let h: u32 = g;
    let i = -(-2147483648);
    let j: i64 = i;
    let k = 200 + 100 - 100;
    let l: u16 = k;
    let m = 1e300 * 2.0 * 3.0;
    let n = &(1.5 * 2.0);
    #[allow(arithmetic_overflow, unconditional_panic)]
    if b == 0 {
        let o = 255 + 1;
        let _: u8 = o;
        let _ = 1 / (3 - 3);
    }
    assert_eq!(l, 100 * 2);
    println!("{b} {d} {f} {h} {j} {l} {m:e} {n}");
}
