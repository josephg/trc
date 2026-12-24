// A closure that uses up a variable whose type is known only after it: as derive_more's `From` has it.
// What it captures, by value or not, is what the type is in the end.
struct D(u8);
impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
impl Default for D { fn default() -> D { D(7) } }

fn id<T>(x: T) -> T { x }
fn sum<I: IntoIterator<Item = u64>>(i: I) -> u64 { i.into_iter().sum() }
fn with<R>(f: impl FnOnce() -> R) -> R { f() }
fn generic<T: std::fmt::Debug>(x: T) { let s = |t| { let c = || id(t); c() }; println!("{:?}", s(x)); }

fn main() {
    let s = |t| with(|| sum(t));
    println!("{}", s(vec![1, 2, 3]));
    let s = |t| with(|| sum(t));
    println!("{}", s([1, 2, 3]));
    let s = |t| { let c = || id(t); c() };
    {
        let _a = s(D(1));
        println!("made");
    }
    let s = |t| { let c = move || { id(t); }; c() };
    s(D(2));
    // In a tuple; not called; twice, of what is `Copy` in the end.
    let s = |t| { let p = (1, t); let c = || id(p); c().1 };
    println!("{}", s(String::from("in a pair")));
    let s = |t| { let _c = || id(t); println!("not called"); };
    s(D(3));
    let s = |t| { let c = || id(t); (c(), c()) };
    println!("{:?}", s(5));
    let t = Default::default();
    let c = || id(t);
    let u: D = c();
    println!("before");
    drop(u);
    generic(vec![1]);
    generic(2);
}
