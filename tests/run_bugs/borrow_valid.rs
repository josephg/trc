// Valid programs that the borrow checker rejected, or could.
struct D(i32);
impl Drop for D { fn drop(&mut self) { print!("d{} ", self.0); } }
impl D { fn n(&self) -> i32 { self.0 } }
fn boxed(n: i32) -> Box<[D]> { let b = Box::new([D(n), D(n + 1)]); b }

// An arm that ends in a panic gives nothing.
fn arms(n: u8) -> i32 { let y; match n { 1 => y = 1, 2 => { y = 2 } _ => unreachable!("no {}", n) } y }
fn moved_back(l: &[u8]) -> usize {
    enum State { A, B }
    let mut state = State::A;
    let mut n = 0;
    for x in l { match (state, x) { (State::A, 1) => { n += 1; state = State::B; } (State::B, _) => { n += 10; state = State::A; } _ => unimplemented!() } }
    n
}
// Each value of a loop is taken apart anew.
fn pairs(l: Vec<(String, String)>) -> usize { let mut n = 0; for (a, _) in l { n += a.len(); drop(a); } n }
// The bounds say that the parameter is a `&mut`, so it is lent on.
struct R<I> { n: u32, i: I }
trait Src<B> {}
impl<'b> Src<&'b mut Vec<u8>> for u8 {}
impl<I> R<I> { fn ev<B>(&mut self, _b: B) -> u32 where I: Src<B> { let _ = &self.i; self.n += 1; self.n } }
fn events(r: &mut R<u8>, buf: &mut Vec<u8>) -> u32 { loop { buf.clear(); let n = r.ev(buf); if n > 3 { return n; } } }
// `x` has a value wherever the condition holds, and elsewhere it does not matter.
fn conditions(b: bool) -> i32 { let x; if !(b && { x = 3; true }) { return 0; } x }
fn lists(v: Vec<u8>) -> usize {
    let l = [&v, &v[1..], &v];
    let r: &[u8] = if v.len() == 9 { &v } else if v.len() == 8 { &v[..] } else { match v[0] { 1 => &v, 2 => return 0, _ => &v[..1] } };
    l.iter().map(|x| x.len()).sum::<usize>() + r.len()
}
fn guards(o: (String, &Result<u8, u8>)) -> String { match o { (mut s, Ok(n) | Err(n)) if *n == 1 => { s.push('!'); s } (s, _) => s } }

fn main() {
    println!("{} {}", boxed(1)[1].n(), &boxed(3)[0].n());
    println!("{} {} {}", arms(1), arms(2), moved_back(&[1, 2, 1]));
    println!("{}", pairs(vec![("ab".into(), "c".into()), ("d".into(), "e".into())]));
    println!("{}", events(&mut R { n: 0, i: 0 }, &mut vec![]));
    println!("{} {}", conditions(true), conditions(false));
    println!("{} {}", lists(vec![1, 2, 3]), lists(vec![5, 6]));
    println!("{} {}", guards(("a".into(), &Err(1))), guards(("b".into(), &Ok(2))));
}
