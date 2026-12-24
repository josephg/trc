// `Fn::(A) -> B` in types, also as the argument of a macro.
struct G<T: ?Sized>(std::marker::PhantomData<T>);
fn f(_: &dyn Fn::(u8) -> u8) {}
macro_rules! size { ($t:ty) => { std::mem::size_of::<$t>() } }
fn main() {
    let _ = G::<dyn Fn::() + ::std::marker::Sync>(std::marker::PhantomData);
    f(&|x| x);
    let b: Box<dyn Fn::(u8) -> u8 + Send> = Box::new(|x| x + 1);
    println!("{} {}", b(3), size!(Box<dyn std::ops::Fn::(u8) -> u8>));
    let v: Vec<&dyn Fn::(u8) -> u8> = vec![&|x| x * 2];
    println!("{}", v[0](4));
}
