// options: -A unused_variables
// Fields without a name that nobody reads, by number or by a pattern; rustc 1.101 names the same.
struct Q(u8); struct R(u8, u8); struct S(u8, (u8, u8)); struct T(R, u8); struct V(u8); struct W(u8, u8); struct X<T>(T, u8); struct Y(u8);
enum A { One(u8), Two(u8, u8), Three(u8), Four(String), Five(u8), Six(u8, u8), Seven(u8), Never(u8) }
enum B { One(u8) } enum Op { Add(Box<Op>, Box<Op>), Num(u8) }
use A::Seven;
impl Drop for W { fn drop(&mut self) { println!("{}", self.1); } }
type Alias = Y;
pub fn main() {
    let t = (1, 2); println!("{} {}", t.0, t.1);
    let q = Q(1); let r = R(1, 2); println!("{}", r.0);
    let s = S(1, (2, 3)); println!("{}", s.1.0);
    let t = T(R(1, 2), 3); println!("{}", t.0.1);
    let v = V(1); let c = |v: V| v.0 + 1; println!("{}", c(v));
    let w = W(1, 2); let x = X(1, 2); println!("{}", x.0);
    let Alias { 0: y } = Y(3); println!("{y}");
    for a in [A::One(1), A::Two(1, 2), A::Three(3), A::Four(String::new()), A::Five(1), A::Six(1, 2), A::Seven(1)] {
        match a { A::One(x) if x > 1 => println!("{x}"), A::Two(_, ref y) => println!("{y}"), A::Three(3) | A::One(_) => {} A::Four(..) => {} A::Six(first, ..) => println!("{first}"), Seven(z) => println!("{z}"), _ => {} }
    }
    match B::One(1) { B::One(_) => {} }
    let o = Op::Add(Box::new(Op::Num(1)), Box::new(Op::Num(2)));
    if matches!(o, Op::Add(_, _)) { println!("add"); }
    println!("{}", eval(&o));
}
fn eval(o: &Op) -> u8 { match o { Op::Add(a, b) => eval(a) + eval(b), Op::Num(_) => 1 } }
