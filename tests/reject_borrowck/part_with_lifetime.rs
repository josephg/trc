// E0506
// The part taken of the result holds what was lent.
struct A<'a> { s: &'a str, own: String }
fn both(s: &mut String) -> (usize, &str) { (s.len(), s) }
fn main() {
    let mut a = A { s: "", own: String::from("a") };
    let s = both(&mut a.own).1;
    a.own = String::new(); //~ ERROR
    a.s = s;
    println!("{}", a.s);
}
