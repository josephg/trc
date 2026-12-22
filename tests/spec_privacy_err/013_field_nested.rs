// E0616: the second of three fields is private
mod a {
    pub struct I { pub c: i32 }
    pub struct M { b: I }
    pub struct O { pub a: M }
    pub fn o() -> O { O { a: M { b: I { c: 1 } } } }
}
fn main() {
    let o = a::o();
    let _x = o.a.b.c; //~
}
