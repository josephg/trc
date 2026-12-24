// A block as const argument has the type of its parameter, wherever it is in the list and in the path.
const S: usize = 52;
fn f<const N: u32, const M: u64>() -> u64 { M }
mod m { pub fn d<const N: u32, const M: u64>() -> u64 { if N == 1 { M } else { 0 } } }
struct A<const M: u64>; impl<const M: u64> A<M> { const V: u64 = M; fn g(self) -> u64 { M } }
const K: u64 = { ((((1 << (S + 1)) + 1) / 3) + 1) * 20 };
fn main() {
    println!("{}", m::d::<1, { ((((1 << (S + 1)) + 1) / 3) + 1) * 20 }>());
    println!("{}", f::<1, { 1 << 40 }>());
    println!("{}", f::<1, { (1 << (S + 1)) + 1 }>());
    println!("{}", f::<1, { ((((1 << (S + 1)) + 1) / 3) + 1) * 20 }>());
    println!("{} {}", A::<{ (1 << S) / 3 }>.g(), <A<{ !(1 << S) }>>::V);
    println!("{} {}", K, A::<{ (1i64 << S) as u64 }>.g());
    let x: u64 = (((1 << (S + 1)) + 1) / 3 + 1) * 20; println!("{x}");
}
