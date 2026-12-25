trait B { type L; }
struct K;
impl B for K { type L = u32; }
fn f<D>(x: u32) -> D where K: B<L = D> { x }
fn main() {}
