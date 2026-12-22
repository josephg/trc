// SPEC 11.5. `return` in the middle of an expression: operands first, then temporaries' and locals' turn.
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
// Prints its number when it is dropped.
struct D(i64);
impl Drop for D {
    fn drop(&mut self) {
        put(b'~');
        p(self.0);
    }
}

enum Res {
    Ok(D),
    Err(D),
}
struct S {
    a: D,
    b: D,
}
fn make(n: i64) -> D {
    p(n);
    D(n)
}
fn get(n: i64, ok: bool) -> Res {
    if ok {
        Res::Ok(make(n))
    } else {
        Res::Err(make(-n))
    }
}
// What `?` stands for.
fn sum(k: i64) -> Res {
    let _l = D(90);
    let s = add(
        match get(1, k != 1) {
            Res::Ok(v) => v,
            Res::Err(e) => return Res::Err(e),
        },
        &make(2),
        match get(3, k != 2) {
            Res::Ok(v) => v,
            Res::Err(e) => return Res::Err(e),
        },
    );
    put(b'.');
    Res::Ok(s)
}
fn add(a: D, b: &D, c: D) -> D {
    D(a.0 + b.0 + c.0)
}
fn literal(k: i64) -> i64 {
    let s = S { b: if k == 0 { return 0 } else { make(1) }, a: if k == 1 { return make(2).0 } else { make(3) } };
    let t = [s, S { a: make(4), b: if k == 2 { return 2 } else { make(5) } }];
    t[0].a.0 + t[1].b.0
}
fn moved(k: i64) -> i64 {
    let a = D(10);
    let b = D(11);
    // `a` is moved into the unfinished tuple.
    let t = (a, if k == 0 { return 0 } else { 1 }, b);
    t.0 .0 + t.1
}
fn loops(k: i64) -> i64 {
    let _a = D(20);
    for i in 0..3 {
        let _b = D(21 + i);
        let mut j = 0;
        loop {
            let _c = D(30 + j);
            if j == 2 {
                break;
            }
            j += 1;
            let _t = (make(40), if i == k { return i * 10 } else { j });
        }
    }
    -1
}
fn result(k: i64) -> D {
    let a = D(50);
    let _g = D(51);
    if k == 0 {
        return a;
    }
    let b = D(52);
    return if k == 1 { b } else { return D(a.0 + b.0) };
}
fn in_return() -> i64 {
    let _a = D(60);
    return (make(61), return make(62).0).1;
}
fn show(r: Res) {
    match r {
        Res::Ok(d) => {
            put(b'k');
            p(d.0);
        }
        Res::Err(d) => {
            put(b'e');
            p(d.0);
        }
    }
}
fn main() {
    show(sum(0));
    nl();
    show(sum(1));
    nl();
    show(sum(2));
    nl();
    for k in 0..4 {
        p(literal(k));
        put(b'|');
    }
    nl();
    p(moved(0));
    p(moved(1));
    nl();
    p(loops(1));
    nl();
    for k in 0..3 {
        p(result(k).0);
        put(b'|');
    }
    nl();
    p(in_return());
    nl();
}
