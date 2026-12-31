// edition: 2021
fn outlives<'a>(_: impl Sized + 'a) {} struct S<'a>(&'a i32); struct M<'a>(&'a mut i32);
fn d<'a>(x: &'a u8) { let l = 1; let y = &l; let c = async move || { println!("{}", *y); }; outlives::<'a>(c()); }
