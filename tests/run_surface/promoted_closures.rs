// A closure that captures nothing is a constant: a pointer to it, or to what it is in, may leave the fn.
struct V { a: i32, f: fn(i32) -> i32 }
fn table() -> &'static V { &V { a: 7, f: |x| x + 1 } }
fn object() -> &'static dyn Fn(i32) -> i32 { &|x| x + 2 }
fn moved() -> &'static dyn Fn() -> String { &move || format!("{}", [1, 2].len()) }
fn generic<T: Default + Into<i64>>() -> &'static [fn() -> i64] { &[|| T::default().into(), || 5] }
fn cast() -> &'static fn(i32) -> i32 { &((|x| x + 6) as _) }
struct D(i32);
impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
#[inline(never)]
fn overwrite(n: i32) -> i32 { let a = [n; 64]; a.iter().sum() }
fn main() {
    let (v, k, m, g) = (table(), object(), moved(), generic::<i32>());
    println!("{}", overwrite(3));
    println!("{} {} {} {} {} {}", v.a, (v.f)(1), k(1), m(), g[0](), g[1]());
    println!("{}", cast()(1));
    let x = 4;
    // These capture `x`, or a parameter has its name.
    let c = &|y| x + y;
    let t = &|| format!("{x}");
    let f: &'static dyn Fn(i32) -> i32 = &|x| x * 2;
    println!("{} {} {}", c(1), t(), f(3));
    let d = &|| D(1);
    d();
    println!("{}", empty().len());
    println!("end");
}
// An array without elements lasts for ever, but what it was made of is dropped at once.
#[allow(dead_code)]
fn empty() -> &'static [D; 0] { let d = D(7); &[d; 0] }
