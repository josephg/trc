// edition: 2021
fn outlives<'a>(_: impl Sized + 'a) {} struct S<'a>(&'a i32); struct M<'a>(&'a mut i32);
fn g<'a, 'b>(x: S<'a>, z: &'b u8) { let c = async move |z: &'b u8| { println!("{} {}", *x.0, z); }; outlives::<'a>(c(z)); }
