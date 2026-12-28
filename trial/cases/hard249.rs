use lab::*; enum L { Nil, Cons(u8, Box<L>) }
fn sum(l: L) -> u8 { match l { L::Nil => 0, L::Cons(n, rest) => n + sum(*rest) } }
fn len(l: &L) -> usize { let mut n = 0; let mut at = l; while let L::Cons(_, next) = at { n += 1; at = next; } n }
fn main() { let l = L::Cons(1, Box::new(L::Cons(2, Box::new(L::Nil)))); show!(len(&l)); show!(sum(l)); }
