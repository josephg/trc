// A call of a constructor in parentheses extends what it borrows as one without does.
// (`(id)(&temp())` does not: tests/reject_bugs/argument_of_wrapped_fn.rs.)
struct D(&'static str);
impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
struct T<'a>(&'a D, i32);
mod m { pub enum E<'a> { A(&'a super::D) } }
fn temp() -> String { String::from("t") }
fn main() {
    let x = (Some)(&temp());
    let t = (T)(&D("struct"), 1);
    let e = (m::E::A)(&D("variant"));
    let two = (Some)((Some)(&D("inner")));
    let n = (Some)(&D("gone")).is_some();
    let c = (Some)(&5 as &i32);
    let m::E::A(d) = &e;
    println!("{x:?} {} {} {} {} {n} {c:?}", t.0.0, t.1, d.0, two.unwrap().unwrap().0);
}
