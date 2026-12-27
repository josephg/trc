// The conflict of `a += &a` is told where the statement begins, not at its operator.
struct A(i32);
impl std::ops::AddAssign<&A> for A {
    fn add_assign(&mut self, other: &A) {
        self.0 += other.0;
    }
}
fn main() {
    let mut a = A(1);
    a
        //~^ ERROR cannot borrow `a` as mutable because it is also borrowed as immutable
        += &a;
    println!("{}", a.0);
}
