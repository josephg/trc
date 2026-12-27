// The arguments of a tuple struct live as long as the `let` also where it is written with its types: the `>` before the `(` is no operator.
use std::option::Option::{self, Some as S};

struct D(&'static str);
impl Drop for D { fn drop(&mut self) { print!("{} ", self.0); } }
struct T<A, B>(A, B);
mod m { pub struct U<'a, X>(pub &'a X, pub u8); }

fn main() {
    let a = Option::Some::<&D>(&D("a"));
    let b = S::<Option<&D>>(Some::<&D>(&D("b")));
    let c = Some(Ok::<_, ()>(if true { &D("c") } else { panic!() }));
    let d = { print!("in "); { m::U::<_>(&D("d"), 1) } };
    let e = T::<Vec<Vec<u8>>, &D>(vec![], &D("e"));
    let f = &m::U::<D>(&{ D("f") }, 2);
    let g = 1 > *&2;
    print!("{}{}{}{}{}{} {g} ", a.unwrap().0, b.unwrap().unwrap().0, c.unwrap().unwrap().0, d.0 .0, e.1 .0, f.0 .0);
    println!("{}{} end", d.1 + f.1, e.0.len());
}
