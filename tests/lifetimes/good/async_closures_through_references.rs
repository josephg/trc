// edition: 2021
fn outlives<'a>(_: impl Sized + 'a) {}
struct S<'a>(&'a i32);
struct M<'a>(&'a mut i32);
fn a<'a>(x: &S<'a>) { let c = async || { println!("{}", *x.0); }; outlives::<'a>(c()); let c = async move || { println!("{}", *x.0); }; outlives::<'a>(c()); }
fn b<'a>(x: S<'a>, y: &'a u8) { let c = async move |z: &'a u8| { println!("{} {}", *x.0, z); }; outlives::<'a>(c(y)); }
fn c<'a>(x: &'a S<'a>) { let c = async move || { let y = x; println!("{}", *y.0); }; outlives::<'a>(c()); }
