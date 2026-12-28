use lab::*; enum E { A(u8, Option<bool>), B { x: (i32, char) }, C }
fn f(e: &E) -> i32 { match e { E::A(0, _) => 1, E::A(_, Some(true)) => 2, E::A(n, _) => *n as i32, E::B { x: (y, 'a') } => *y, E::B { x: (_, _) } => -1, E::C => 0 } }
fn main() { show!(f(&E::A(0, None)), f(&E::A(1, Some(true))), f(&E::A(7, Some(false))), f(&E::B { x: (40, 'a') }), f(&E::B { x: (40, 'b') }), f(&E::C)); }
