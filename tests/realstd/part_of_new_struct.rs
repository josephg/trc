// A field taken out of a struct that is just made, the last field of which moves a variable.
struct D(i32);
impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
struct P { a: D, b: D }
struct Q(D, D);
fn main() {
    let v = D(1); let x = P { a: D(2), b: v }.a; println!("{}", x.0);
    let v = D(3); let x = Q(D(4), v).0; println!("{}", x.0);
    let v = (D(5), 0); let x = P { a: D(6), ..P { a: D(7), b: v.0 } }; println!("{} {}", x.a.0, x.b.0);
    let v = P { a: D(8), b: D(9) }; let x = P { a: D(10), ..P { b: v.b, a: v.a } }.b; println!("{}", x.0);
}
