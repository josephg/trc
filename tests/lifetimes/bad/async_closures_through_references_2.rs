// edition: 2021
fn outlives<'a>(_: impl Sized + 'a) {} struct S<'a>(&'a i32); struct M<'a>(&'a mut i32);
fn b<'a>(x: &M<'a>) { let c = async move || { println!("{}", *x.0); }; outlives::<'a>(c()); }
