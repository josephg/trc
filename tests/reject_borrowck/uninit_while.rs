fn f(b: bool) -> i32 { let x: i32; while b { x = 1; break; }
 x //~ used binding `x`
}
fn main() {}
