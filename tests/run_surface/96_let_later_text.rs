// `let s;` whose type, two words, is only known from a later assignment, and then `&s`.
macro_rules! d { ($v:block) => {$v} }
fn show(s: &&str, l: &&[u8]) -> usize { s.len() + l.len() }
fn main() {
    let s; s = "it works!"; println!("{}", s);
    let t; d!({ t = "in a block"; }); assert_eq!(t, "in a block");
    let (a, b); if s.len() == 9 { a = "one"; } else { a = "three"; } b = &[1u8, 2, 3][..];
    println!("{} {:?} {}", a, b, show(&a, &b));
    let f: Box<dyn Fn(u8) -> u8>; let g; g = Box::new(|x: u8| x + 1) as Box<dyn Fn(u8) -> u8>; let r = &g; println!("{}", r(4)); f = g; println!("{}", (&f)(5));
    let mut m; m = "x"; let p = &mut m; *p = "changed"; println!("{}", m);
}
