// SPEC 11.5. Temporaries of a block's tail expression drop after the block's locals (edition 2021).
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

impl D {
    fn val(&self) -> i64 {
        self.0
    }
}
struct Holder {
    d: D,
}
impl Holder {
    fn peek(&self) -> &D {
        &self.d
    }
}
fn make(n: i64) -> D {
    p(n);
    D(n)
}
fn tail() -> i64 {
    let _a = D(1);
    make(2).val()
}
fn returned() -> i64 {
    let _a = D(1);
    return make(2).val();
}
fn bound() -> i64 {
    let _a = D(1);
    let r = make(2).val();
    r
}
fn param(_a: D) -> i64 {
    let _b = D(4);
    make(5).val()
}
fn by_if(c: bool) -> i64 {
    let _a = D(1);
    if c {
        let _b = D(2);
        make(3).val()
    } else {
        make(4).val() + make(5).val()
    }
}
fn by_match(k: i64) -> i64 {
    let _a = D(1);
    match k {
        0 => make(2).val(),
        1 => {
            let _b = D(3);
            make(4).val()
        }
        _ => 0,
    }
}
fn nested() -> i64 {
    let _a = D(1);
    {
        let _b = D(2);
        {
            let _c = D(3);
            make(4).val()
        }
    }
}
fn unit() {
    let _a = D(1);
    p(make(2).val())
}
fn unit_semi() {
    let _a = D(1);
    p(make(2).val());
}
fn main() {
    p(tail());
    nl();
    p(returned());
    nl();
    p(bound());
    nl();
    p(param(D(3)));
    nl();
    p(by_if(true));
    p(by_if(false));
    nl();
    p(by_match(0));
    p(by_match(1));
    nl();
    p(nested());
    nl();
    unit();
    put(b'|');
    unit_semi();
    nl();
    // As an operand the block's temporaries live to the end of the whole statement.
    let x = {
        let _i = D(10);
        make(11).val()
    } + {
        let _j = D(12);
        make(13).val()
    };
    put(b';');
    p(x);
    nl();
    for i in 0..2 {
        let _l = D(20);
        p(make(21 + i).val())
    }
    nl();
    let h = Holder { d: D(30) };
    let y = {
        let _k = D(31);
        h.peek().val() + (Holder { d: make(32) }).peek().val()
    };
    p(y);
    nl();
}
