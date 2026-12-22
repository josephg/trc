// A state machine written as a table: nested groups, blocks with captures of the caller's names, and `self` passed in.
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

macro_rules! machine {
    (
        $M:ident { $($data:ident: $dt:ty = $init:expr),* $(,)? }
        states { $first:ident $(, $state:ident)* }
        input $In:ty;
        $(
            $from:ident($me:ident) {
                $($p:pat $(if $g:expr)? => $to:ident $(do $act:block)?),+ $(,)?
            }
        )+
    ) => {
        #[derive(Clone, Copy)]
        enum State { $first $(, $state)* }
        struct $M {
            state: State,
            $($data: $dt),*
        }
        impl $M {
            fn new() -> Self {
                $M { state: State::$first, $($data: $init),* }
            }
            fn step(&mut self, input: $In) {
                self.state = match self.state {
                    $(
                        State::$from => {
                            let $me = &mut *self;
                            match input {
                                $($p $(if $g)? => { $($act)? State::$to })+
                            }
                        }
                    )+
                };
            }
            fn number(&self) -> i64 {
                self.state as i64
            }
        }
    };
}
machine! {
    Scanner { words: i64 = 0, value: i64 = 0, total: i64 = 0, }
    states { Blank, Word, Number, Failed }
    input u8;
    Blank(m) {
        b' ' => Blank,
        d @ b'0'..=b'9' => Number do { m.value = (d - b'0') as i64; },
        b'a'..=b'z' | b'A'..=b'Z' => Word do { m.words += 1; },
        _ => Failed,
    }
    Word(_m) {
        b' ' => Blank,
        c if c < b'!' => Failed,
        _ => Word
    }
    Number(m) {
        b' ' => Blank do { m.total += m.value; },
        d @ b'0'..=b'9' if m.value < 100_000 => Number do { m.value = m.value * 10 + (d - b'0') as i64 },
        _ => Failed
    }
    Failed(_m) { _ => Failed }
}
macro_rules! feed {
    ($($t:literal)*) => {
        $({
            let mut m = Scanner::new();
            let t = $t;
            for i in 0..t.len() {
                m.step(t[i]);
            }
            p(m.words);
            p(m.total);
            p(m.number());
            nl();
        })*
    };
}
fn main() {
    feed!(b"two and 12 and 30 " b"x9 10" b"5 a#b 7 " b"12x a" b"" b"1234567 ");
}
