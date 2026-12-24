// edition: 2024
#![feature(gen_blocks)]
fn count(n: u32) -> impl Iterator<Item = u32> { gen move { for i in 0..n { yield i * i; } } }
gen fn words<'a>(s: &'a str) -> &'a str { for w in s.split(' ') { if w.is_empty() { return; } yield w; } }
struct D(u8);
impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
struct T(Vec<i32>);
impl T { gen fn rev(&self) -> &i32 { for x in self.0.iter().rev() { yield x; } } }
gen fn generic<A: Clone, I: Iterator<Item = A>>(i: I) -> (A, A) { for a in i { yield (a.clone(), a); } }
fn main() {
    println!("{:?}", count(5).collect::<Vec<_>>());
    println!("{:?}", words("a bc def  x").map(|s| s.len()).sum::<usize>());
    for x in T(vec![1, 2, 3]).rev() { print!("{x} "); }
    println!("{:?}", generic(["a".to_string(), "b".to_string()].into_iter()).collect::<Vec<_>>());
    let mut g = gen { let _a = D(1); yield 1; let _b = D(2); yield 2; };
    println!("{:?}", g.next());
    println!("{:?}", g.next());
    drop(g);
    let mut g = gen { yield "x"; };
    println!("{:?} {:?} {:?} {:?}", g.next(), g.next(), g.next(), g.size_hint());
    let b: Box<dyn Iterator<Item = u32>> = Box::new(count(3));
    println!("{:?}", b.zip(count(9).skip(2)).last());
    let gen_ = 5; println!("{gen_}");
}
