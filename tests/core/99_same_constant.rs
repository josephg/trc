// Equal constants have one address, whichever fn or instance of it has them.
struct V { f: fn(u32) -> u32, n: u32 }
fn g<const N: u32>(x: u32) -> u32 { x + N }
const fn mk<const N: u32>() -> V { V { f: g::<N>, n: N } }
fn a<T>() -> &'static V { &V { f: g::<3>, n: 3 } }
fn b<T>() -> &'static V { const { &V { f: g::<3>, n: 3 } } }
trait C { const V: &'static V; } impl<T> C for Vec<T> { const V: &'static V = &mk::<3>(); }
static S1: [u8; 2] = [7, 8]; static S2: [u8; 2] = [7, 8];
fn main() {
    let l = [a::<u8>(), a::<u16>(), b::<u8>(), <Vec<u8>>::V, <Vec<String>>::V];
    println!("{} {}", l.iter().all(|x| std::ptr::eq(*x, l[0])), l.iter().map(|x| (x.f)(1) + x.n).sum::<u32>());
    println!("{} {}", !std::ptr::eq(&S1, &S2), S1 == S2);
    let w: Waker = std::sync::Arc::new(W).into(); println!("{}", w.will_wake(&w.clone()));
}
