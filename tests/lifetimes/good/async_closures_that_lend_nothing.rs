// edition: 2021
fn outlives<'a>(_: impl Sized + 'a) {}
fn a<'a>(x: &'a i32) { let c = async || { println!("{}", *x); }; outlives::<'a>(c()); }
fn b(v: &Vec<u8>) { let c = async move || { println!("{}", v.len()); }; let f = c(); drop(c); drop(f); }
