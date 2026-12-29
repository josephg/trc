// edition: 2015
// `::name` is an item of the crate, not one of the module around it; and type arguments that patterns write.
fn f() -> i32 { 1 }
struct N(i32);
const C: i32 = 5;
mod within {
    fn f() -> i32 { 2 }
    struct N(i64, i64);
    const C: i32 = 6;
    mod std { pub fn f() -> i32 { 3 } }
    pub fn all() -> String {
        let n = ::N(4);
        let ::N(x) = n;
        let y = N(7, 8);
        let v: ::std::vec::Vec<u8> = ::std::vec::Vec::new();
        let is = match 5 { ::C => "root", _ => "else" };
        format!("{} {} {} {} {} {} {} {} {}", f(), ::f(), x, y.0 + y.1, std::f(), v.len(), C, is, ::std::mem::size_of::<::N>())
    }
}
struct Two<A, B> { a: A, b: B }
type Of<A> = Two<A, char>;
fn main() {
    println!("{}", within::all());
    let s = Of { a: 4, b: 'x' };
    match s { Of::<u8> { a, b } => println!("{a} {b} {}", ::std::mem::size_of_val(&a)) }
    let l = Vec::new();
    match l.first() { Some::<&u16>(x) => println!("{x}"), None => println!("none") }
    let o = "12".parse().ok();
    if let Option::<i8>::Some(n) = o { println!("{} {n}", ::std::mem::size_of_val(&n)); }
    let t = ("3".parse(), 0);
    match t { (Ok::<u64, _>(n), 0) => println!("{}", ::std::mem::size_of_val(&n)), _ => {} }
}
