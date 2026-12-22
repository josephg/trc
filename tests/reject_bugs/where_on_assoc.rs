trait Op where Self::Output: Copy { type Output; }
struct N; struct A; impl Op for A { type Output = N; }
fn main() { }
