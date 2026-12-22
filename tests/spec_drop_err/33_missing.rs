// E0046: an impl without `drop`
struct P(i64);
impl Drop for P {}
fn main() {
    let _p = P(1);
}
