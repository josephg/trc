// Repetitions in repetitions, up to three deep; an outer variable inside an inner repetition of another one.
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

macro_rules! matrix {
    ($([$($e:expr),*]),*) => { [$([$($e),*]),*] };
}
macro_rules! sums {
    ($($($e:expr),+);*) => { [$(0 $(+ $e)+),*] };
}
macro_rules! cube {
    ($($($($e:literal)*);*)|*) => { 0 $(+ 100 * (0 $(+ 10 * (0 $(+ $e)*))*))* };
}
macro_rules! scaled {
    ($($k:literal: $($e:literal),*;)*) => { 0 $($(+ $k * $e)*)* };
}
macro_rules! table {
    ($($e:ident { $($v:ident($($t:ty),*) = $code:expr),* })*) => {
        $(
            enum $e {
                $($v($($t),*)),*
            }
            impl $e {
                fn code(&self) -> i64 {
                    match self {
                        $($e::$v(..) => $code),*
                    }
                }
            }
        )*
    };
}
macro_rules! dispatch {
    ($x:expr; $($($p:literal)|+ => { $($s:expr);* })*) => {
        match $x {
            $($($p)|+ => { $($s;)* })*
            _ => {}
        }
    };
}
// `$f` has depth 1 and is repeated along with the arguments.
macro_rules! calls {
    ($($f:ident: $(($($a:expr),*))*;)*) => {
        $($(p($f($($a),*));)*)*
    };
}
// One of depth 0 may stand at any depth.
macro_rules! offset {
    ($o:expr; $($($e:expr),*);*) => { [$([$($e + $o),*]),*] };
}
macro_rules! optional_groups {
    ($($n:ident $(= $($e:expr)+ ;)?),*) => { 0 $(+ $n $(* (0 $(+ $e)+))?)* };
}
table! {
    Token { Num(i64) = 1, Pair(u8, u8) = 2, End() = 3 }
    Color { Rgb(u8, u8, u8) = 4 }
}
fn add(a: i64, b: i64) -> i64 {
    a + b
}
fn neg(a: i64) -> i64 {
    -a
}
fn main() {
    let m = matrix!([1, 2, 3], [4, 5, 6]);
    p(m[0][2] * m[1][1]);
    p(m.len() as i64);
    p(matrix!([[1], [2]], [[3], [4]])[1][1][0]);
    nl();
    let t = sums!(1, 2, 3; 4; 5, 6);
    p(t[0]);
    p(t[1]);
    p(t[2]);
    p(cube!(1 2 3; 4 | 5 | ; 6 7));
    p(scaled!(2: 1, 2, 3; 5: 10; 7: ;));
    nl();
    p(Token::Num(5).code());
    p(Token::Pair(1, 2).code());
    p(Token::End().code());
    p(Color::Rgb(1, 2, 3).code());
    nl();
    for i in 0..5 {
        dispatch!(i;
            0 | 2 => { p(i); p(i + 10) }
            1 => {}
            3 => { put(b'x'); nl() }
        );
    }
    nl();
    calls! {
        add: (1, 2) (3, 4);
        neg: (5) (add(6, 1)) (neg(8));
        neg:;
    }
    let o = offset!(100; 1, 2; 3, 4);
    p(o[1][0] + o[0][1]);
    let (a, b) = (2, 3);
    p(optional_groups!(a = 4 5;, b, a = 1;));
    nl();
}
