// edition: 2021
fn outlives<'a>(_: impl Sized + 'a) {} struct S<'a>(&'a i32); struct M<'a>(&'a mut i32);
fn a<'a>(x: &S<'a>) { let c = async move || { let y = x; println!("{}", *y.0); }; outlives::<'a>(c()); }
