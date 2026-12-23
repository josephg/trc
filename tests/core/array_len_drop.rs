// `len` of an array is a constant, but the array is a value all the same: its parts are made, dropped, borrowed and captured.
struct D(u8);
impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
struct S { a: [D; 2], n: usize }
fn d(i: u8) -> D { println!("make {i}"); D(i) }
fn own(a: [D; 2]) -> usize { [a].len() }
fn ret() -> [D; 2] { [d(5), d(6)] }
fn generic<T, const N: usize>(a: [T; N]) -> usize { let n = a.len(); n + [a].len() }
fn main() {
    println!("{}", own([d(1), d(2)]));
    println!("{}", [d(3), d(4)].len());
    println!("{}", ret().len());
    let n = ret().len() + ret().len();
    println!("{n} {}", generic([d(7), d(8), d(9)]));
    let s = S { a: ret(), n: 1 };
    println!("{} {}", s.a.len(), (&s.a).len() + s.n);
    let c = move || s.a.len();
    println!("{} {}", c(), std::mem::size_of_val(&c));
    drop(c);
    let e = || [d(1)].len();
    println!("{}", e());
    let mut i = 0;
    let mut next = || { i += 1; [i, i, i] };
    println!("{} {}", next().len(), next().len());
    println!("{i}");
    if ret().len() == 2 { println!("end"); }
}
