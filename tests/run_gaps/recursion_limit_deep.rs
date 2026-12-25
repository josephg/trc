// `recursion_limit` also says how deep requirements and constants may be nested, here 256 types.
#![recursion_limit = "600"]
struct Z;
struct S<T>(std::marker::PhantomData<T>);
type S4<T> = S<S<S<S<T>>>>;
type S16<T> = S4<S4<S4<S4<T>>>>;
type S64<T> = S16<S16<S16<S16<T>>>>;
type Deep = S64<S64<S64<S64<Z>>>>;

trait Depth { const DEPTH: u32; type Last; fn depth() -> u32; }
impl Depth for Z { const DEPTH: u32 = 0; type Last = u8; fn depth() -> u32 { 0 } }
impl<T: Depth> Depth for S<T> { const DEPTH: u32 = T::DEPTH + 1; type Last = T::Last; fn depth() -> u32 { T::depth() + 1 } }

fn last<T: Depth<Last = u8>>() -> u8 { 7 }

fn main() {
    assert_eq!(Deep::DEPTH, 256);
    assert_eq!(<Deep as Depth>::depth(), 256);
    assert_eq!(last::<Deep>(), 7);
    println!("ok");
}
