fn f() -> &'static i32 { &(1 + 2) }
fn g() -> &'static bool { &!true }
fn h() -> &'static (i32, i32) { &(1, 2 + 3) }
fn neg() -> &'static i32 { &-(7) }
fn use_stack(n: u32) -> u32 { let a = [n; 64]; let mut s = 0; let mut i = 0; while i < 64 { s += a[i] ^ i as u32; i += 1; } if n > 0 { s + use_stack(n - 1) } else { s } }
fn main() { let a = f(); let b = g(); let c = h(); let d = neg(); let n = use_stack(20); println!("{} {} {} {} {} {}", *a, *b, c.0, c.1, *d, n); }
