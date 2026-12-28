// A pattern whose last alternative is a string, and a type where a tree of a `use` begins.
macro_rules! values {
    ($f:ident($x:ident) { $($k:pat => $e:expr),* $(,)? }) => {
        fn $f($x: &str) -> u8 {
            match $x {
                $($k => $e,)*
                #[allow(unreachable_patterns)]
                other => [$(stringify!($k),)*].join(", ").len() as u8 + other.len() as u8,
            }
        }
    };
}
values!(keys(x) { "a" => 1, "b" | "cc" => 2, "d" => { x.len() as u8 + 2 }, "e" | "f" | "g" => 4 });
macro_rules! around {
    ($l:literal, $m:path, $k:pat, $b:pat) => {
        fn found(x: Option<&str>, y: &[u8]) -> (u8, u8) {
            let a = match x { Some($l | $m) => 5, Some($k) => 1, Some("q") => 7, None => 2, _ => 0 };
            (a, match y { $b => 1, b"q" => 2, _ => 3 })
        }
    };
}
const Z: &str = "z";
around!("l", Z, "b" | "c", b"b" | b"c");
#[derive(Debug, PartialEq)]
pub struct Top;
pub mod deep { #[derive(Debug, PartialEq)] pub struct Inner; }
macro_rules! uses {
    ($name:ident, $t:ty, $u:path, $last:ident) => {
        mod $name {
            use super::{$t, deep as other, $u as Renamed};
            pub fn both() -> (Top, Renamed) { let _ = other::$last; (Top, Renamed) }
        }
    };
}
macro_rules! passes { ($t:ty, $u:path) => { uses!(m, $t, $u, Inner); }; }
passes!(Top, deep::Inner);
fn main() {
    println!("{:?}", ["a", "b", "cc", "d", "g", "x"].map(keys));
    println!("{:?} {:?} {:?}", found(Some("z"), b"c"), found(Some("c"), b"q"), found(None, b""));
    println!("{:?}", m::both());
}
