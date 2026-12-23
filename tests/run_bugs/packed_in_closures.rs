// What is noted of places, that they are in something packed or that a text is in a constant, is said of one body: closures and constants have their own, with the same numbers.
#[repr(packed)] #[derive(Clone, Copy)] struct K { a: u32, b: u32 }
#[derive(Clone, Copy)] struct N { a: u32, b: u32 }
fn main() {
    let (k, n) = (K { a: 1, b: 2 }, N { a: 3, b: 4 });
    let (pk, pn) = (&k, &n);
    let f = || pk.b; let g = || { let r = &pn.b; *r };
    println!("{} {}", f(), g());
    let f = |x: &K| x.a + { x.b }; let g = |x: &N| { let (r, s) = (&x.a, &x.b); *r + *s };
    println!("{} {}", f(&k), g(&n));
    let mut m = k; m.b = { let r = &pn.b; *r + 1 }; println!("{}", { m.b });
    let y = 7; println!("{} {}", { let f = |s: &str| print!("[{s}]"); f("x"); print!("text "); y }, format_args!("t{}", y));
    let c = |i: usize| match "abc" { s if i == 0 => &s[1..], s => &s[..i] }; let d = |t: &'static str, i: usize| match t { s if i == 0 => &s[1..], s => &s[..i] };
    println!("{} {} {}", c(0), c(2), d("xyz", 1));
}
