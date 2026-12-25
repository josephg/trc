pub fn eat<T: ?Sized>(_: &T) {}
fn a(five: u8) { let f = async move |x: u8| -> u8 { x + five }; eat(&f(1)); }
fn b(five: u8) { let f = async move |x: u8| { x + five }; eat(&f(1)); }
fn c(five: u8) { let f = async |x: u8| { x + five }; eat(&f(1)); }
fn d(five: u8) { let f = async move |x: u8| { x + five }; let r = f(1); eat(&r); }
fn e(five: u8) { let f = async move |x: u8| { x + five }; let _r = f(1); }
fn f(five: u8) { let f = async move |x: u8| { x + five }; f(1); }
fn g(five: String) { let f = async move |x: u8| { five.len() }; eat(&f(1)); }
fn h(five: &str) { let f = async move |x: u8| { five.len() }; eat(&f(1)); }
fn i(five: &str) { let f = move |x: u8| { async move { five.len() } }; eat(&f(1)); }
fn main() {}
