// edition 2021
fn f<'a>(v: &'a u8, _: &u8) -> impl Fn() -> u8 {
 move || *v }
fn main() {}
