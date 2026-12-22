// E0449: `pub` on an item of a trait impl
trait T { fn f(&self); }
impl T for i32 {
    pub fn f(&self) {} //~
}
fn main() { 1i32.f(); }
