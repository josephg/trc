// Where a call with braces ends its statement, and where it is an operand: `m! { .. } - 1`, `m! { .. }.f`, calls in
// front of `;`, `?`-like postfixes.
extern "C" {
    fn putchar(c: i32) -> i32;
}
fn put(c: u8) {
    unsafe {
        putchar(c as i32);
    }
}
fn digits(n: u64) {
    if n >= 10 {
        digits(n / 10);
    }
    put(b'0' + (n % 10) as u8);
}
// Prints `n` and a space.
fn p(n: i64) {
    if n < 0 {
        put(b'-');
        digits((n as u64).wrapping_neg());
    } else {
        digits(n as u64);
    }
    put(b' ');
}
fn nl() {
    put(b'\n');
}

macro_rules! v {
    ($e:expr) => {
        $e
    };
}
macro_rules! say {
    ($e:expr) => {
        p($e)
    };
}
struct S {
    f: i64,
}
impl S {
    fn show(&self) -> i64 {
        p(self.f);
        self.f
    }
}
fn two_statements() -> i64 {
    // A statement of type `()`, and then `-3`.
    say! { 1 }
    -3
}
fn two_statements_star(x: &i64) -> i64 {
    say! { 2 }
    *x
}
fn operand() -> i64 {
    v!(1) - 3
}
fn operand_in_parens() -> i64 {
    (v! { 1 } - 3)
}
fn operand_after_let() -> i64 {
    let r = v! { 1 } - 3;
    r
}
fn method() -> i64 {
    v! { S { f: 5 } }.show();
    v! { S { f: 6 } }.show() - 1
}
fn in_return(b: bool) -> i64 {
    if b {
        return v! { 1 } + 1;
    }
    let a = [v! { 1 } + 1, v! { 3 }];
    a[v! { 1 } - 1] * a[1]
}
fn assign() -> i64 {
    let mut a = S { f: 1 };
    v!(a.f) = 5;
    v!(a.f) += 1;
    v![a].f *= 2;
    a.f
}
fn arms(x: i64) -> i64 {
    match x {
        1 => v! { 10 },
        2 => v! { 10 } + 1,
        3 => v!(10) - 1,
        _ => v! { S { f: x } }.f,
    }
}
fn main() {
    p(two_statements());
    p(two_statements_star(&9));
    p(operand());
    p(operand_in_parens());
    p(operand_after_let());
    nl();
    p(method());
    p(in_return(true));
    p(in_return(false));
    p(assign());
    nl();
    for i in 1..5 {
        p(arms(i));
    }
    p(-v! { 4 });
    p(v! { 4 } as u8 as i64);
    p((v! { 4 } < 5) as i64);
    p(if v! { true } { 1 } else { 2 });
    let mut n = 0;
    while v! { n } < 3 {
        n += 1;
    }
    p(n);
    nl();
}
