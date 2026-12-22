// SPEC 11.5. A `match` or `if let` without `;` at the end of a block without value is its tail expression, so the
// temporaries of its scrutinee outlive the block's locals; pattern bindings and parameters go later still.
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
    fn opt(&self) -> Opt {
        if self.0 % 2 == 0 {
            Opt::Some(D(self.0 * 10))
        } else {
            Opt::None
        }
    }
    fn n(&self) -> i64 {
        self.0
    }
}
enum Opt {
    None,
    Some(D),
}
// Local 1, then the temporary 2.
fn tail_match() {
    let _a = D(1);
    match D(2).n() {
        2 => p(100),
        _ => p(101),
    }
}
// The temporary 2, then local 1.
fn statement_match() {
    let _a = D(1);
    match D(2).n() {
        2 => p(100),
        _ => p(101),
    };
}
fn tail_if_let() {
    let _a = D(1);
    if let Opt::Some(x) = D(4).opt() {
        let _b = D(3);
        p(x.0);
    } else {
        p(102);
    }
}
fn parameter(_p: D) {
    let _a = D(1);
    match D(6).opt() {
        Opt::Some(_) => p(103),
        Opt::None => p(104),
    }
}
fn returning(_p: D, early: bool) {
    let _a = D(1);
    match D(8).n() {
        8 => {
            let _b = D(2);
            if early {
                return;
            }
            p(105);
        }
        _ => {}
    }
}
// A plain block at the end passes the tail on; the block of an `if` does not.
fn nested(deep: bool) {
    let _a = D(1);
    {
        let _b = D(2);
        if deep {
            let _c = D(3);
            match D(5).n() {
                _ => p(106),
            }
        } else {
            match D(7).n() {
                _ => p(107),
            }
        }
    }
}
fn plain_blocks() {
    let _a = D(1);
    {
        let _b = D(2);
        match D(3).n() {
            _ => p(108),
        }
    }
}
fn in_loops() {
    for i in 0..3 {
        let _a = D(i);
        match D(i + 10).n() {
            10 => {}
            11 => continue,
            _ => break,
        }
    }
}
fn bound(o: Opt) {
    match o {
        Opt::Some(x) => {
            let _a = D(1);
            match D(x.0 + 1).n() {
                _ => p(109),
            }
        }
        Opt::None => {}
    }
}
fn main() {
    tail_match();
    nl();
    statement_match();
    nl();
    tail_if_let();
    nl();
    parameter(D(9));
    nl();
    returning(D(9), true);
    nl();
    returning(D(9), false);
    nl();
    nested(true);
    nl();
    nested(false);
    nl();
    plain_blocks();
    nl();
    in_loops();
    nl();
    bound(Opt::Some(D(20)));
    nl();
}
