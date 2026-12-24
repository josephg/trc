// An array of a type without values has none either, whatever the patterns look at.
#[derive(Clone, Copy)] enum V {}
struct S<T>(T, bool);
enum E<T> { A(T, bool), B }
fn a(n: i32, x: S<[V; 2]>) -> i32 { match x { S(.., true) if n > 5 => 0, S([..], false) => 1 } }
fn b(x: E<[V; 2]>) -> i32 { match x { E::B => 1, E::A([..], true) => 2 } }
fn c(x: ([[V; 2]; 1], Option<u8>)) -> i32 { match x { ([[..], ..], None) => 1 } }
fn d(x: ([V; 0], bool)) -> i32 { match x { ([..], false) => 1, ([], true) => 2 } }
fn main() { println!("{} {}", b(E::B), d(([], true))); let _ = (a, c); }
