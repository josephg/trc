use std::any::type_name;
macro_rules! make { ($n:ident) => { struct $n; println!("made {}", type_name::<$n>()); } }
macro_rules! outer { ($f:ident) => { fn $f() { struct Own; println!("own {}", type_name::<Own>()); make!(Made); } } }
macro_rules! only { ($n:ident) => { struct $n; } }
outer!(whole);
async fn later() -> &'static str { struct Aw; type_name::<Aw>() }
fn poll<F: std::future::Future>(f: F) -> F::Output { let mut f = std::pin::pin!(f); match f.as_mut().poll(&mut std::task::Context::from_waker(std::task::Waker::noop())) { std::task::Poll::Ready(x) => x, _ => panic!() } }
fn main() {
    make!(One); only!(Two); println!("{}", type_name::<Two>());
    whole();
    println!("{}", poll(later()));
    println!("{}", poll(async { struct Ab; type_name::<Ab>() }));
    println!("{}", poll(async move { struct Am; type_name::<Am>() }));
    let a = |x: u8| -> &'static str { if x == 1 { struct Ret; return type_name::<Ret>(); } "" }; println!("{}", a(1));
    let b = || { let c = || { struct Two2; type_name::<Two2>() }; c() }; println!("{}", b());
    let d = move || { mod deep { pub mod er { pub struct M; pub fn f() -> &'static str { struct I; std::any::type_name::<I>() } } } format!("{} {}", type_name::<deep::er::M>(), deep::er::f()) }; println!("{}", d());
    let e = || { make!(Four); }; e();
    println!("{:?}", { mod p { pub fn path() -> &'static str { module_path!() } } p::path() });
    fn g() { fn h() { struct H; println!("{} {}", type_name::<H>(), std::any::type_name_of_val(&h)); } h() } g();
    let j = || { fn k() {} std::any::type_name_of_val(&k) }; println!("{}", j());
}
