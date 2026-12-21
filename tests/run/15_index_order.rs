extern "C" { fn putchar(c: i32) -> i32; }
fn p(n: u8) { unsafe { putchar((b'0' + n) as i32); } }
fn g(a: (u8, u8)) -> u8 { match a { (x, _) | (_, x) if x > 3 => x, _ => 0 } }
fn main() {
    let a = [1u8, 2]; let b = [3u8, 4];
    let mut pt = &a;
    p(pt[{ pt = &b; 1 }]);
    p(pt[0]);
    p(g((1, 5))); p(g((7, 5))); p(g((1, 2)));
}
