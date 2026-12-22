// Macro calls as patterns: whole ones, inside others, in `let`, `for`, parameters and closures.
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

enum Tree {
    Leaf(i64),
    Node(i64, i64),
    Named { id: i64, flag: bool },
}
macro_rules! vowel {
    () => {
        b'a' | b'e' | b'i' | b'o' | b'u'
    };
}
macro_rules! digit {
    () => {
        b'0'..=b'9'
    };
}
macro_rules! pair {
    ($a:pat, $b:pat) => {
        ($a, $b)
    };
}
macro_rules! node {
    ($a:ident) => {
        Tree::Node($a, _)
    };
    (_ $b:ident) => {
        Tree::Node(_, $b)
    };
}
macro_rules! named {
    ($($f:ident $(= $p:pat)?),*) => {
        Tree::Named { $($f $(: $p)?,)* .. }
    };
}
macro_rules! at {
    ($n:ident, $p:pat_param) => {
        $n @ $p
    };
}
macro_rules! neg {
    ($l:literal) => {
        -$l
    };
}
macro_rules! constant {
    () => {
        MAGIC
    };
}
macro_rules! class {
    ($e:expr) => {
        match $e {
            vowel!() => 1,
            digit!() => 2,
            at!(c, b'x'..=b'z') => c as i64,
            _ => 0,
        }
    };
}
const MAGIC: i64 = 77;
fn tree(t: &Tree) -> i64 {
    match t {
        Tree::Leaf(neg!(5)) => 1,
        Tree::Leaf(constant!()) => 2,
        Tree::Leaf(at!(n, 1..=9)) => *n * 10,
        Tree::Leaf(_) => 3,
        node!(a) if *a > 100 => *a,
        node!(_ b) => *b,
        named!(id, flag = true) => *id,
        named![id = 1 | 2] => 4,
        named! {} => 5,
    }
}
fn params(pair!(a, b): (i64, i64), pair!(_, c): (i64, i64)) -> i64 {
    a * 100 + b * 10 + c
}
fn main() {
    p(class!(b'e'));
    p(class!(b'7'));
    p(class!(b'y'));
    p(class!(b'b'));
    nl();
    p(tree(&Tree::Leaf(-5)));
    p(tree(&Tree::Leaf(77)));
    p(tree(&Tree::Leaf(4)));
    p(tree(&Tree::Leaf(40)));
    p(tree(&Tree::Node(101, 6)));
    p(tree(&Tree::Node(100, 6)));
    p(tree(&Tree::Named { id: 9, flag: true }));
    p(tree(&Tree::Named { id: 2, flag: false }));
    p(tree(&Tree::Named { id: 3, flag: false }));
    nl();
    let pair!(x, pair!(y, _)) = (1, (2, 3));
    p(x * 10 + y);
    p(params((1, 2), (3, 4)));
    let mut t = 0;
    let a = [(1, 2), (3, 4)];
    for at!(i, _) in 0..2 {
        let pair![u, w] = a[i];
        t += u * w;
    }
    p(t);
    let f = |pair!(q, r): (i64, i64)| q - r;
    p(f((9, 4)));
    if let pair!(1 | 2, at!(z, _)) = (2, 8) {
        p(z);
    }
    let mut k = 0;
    while let neg!(1) | 0 | 1 = k {
        k += 1;
    }
    p(k);
    nl();
}
