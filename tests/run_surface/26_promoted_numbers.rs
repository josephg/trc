// References to constants outlive the fn, also if the type is known only later.
extern "C" { fn exit(c: i32) -> !; }
fn five() -> &'static i128 { &5 }
fn six() -> &'static i128 { let r = &6; r }
fn seven() -> (&'static i128, &'static f64) { (&7, &2.5) }
fn eight() -> &'static &'static u128 { &&8 }
fn neg() -> &'static i128 { &-9 }
fn deep(n: i128) -> i128 { let a = [n; 16]; if n > 0 { deep(n - 1) + a[3] } else { 0 } }
fn ck(b: bool, c: i32) { if !b { unsafe { exit(c) } } }
fn main() {
    let (a, b, (c, f), d, e) = (five(), six(), seven(), eight(), neg());
    ck(deep(20) == 210, 1);
    ck(*a == 5, 2); ck(*b == 6, 3); ck(*c == 7, 4); ck(*f == 2.5, 5); ck(**d == 8, 6); ck(*e == -9, 7);
}
