// Fns with lifetimes, but no other parameters, have a symbol.
#[unsafe(no_mangle)] extern "C" fn first_of<'a>(x: &'a [i32; 2]) -> &'a i32 { &x[0] }
struct S<'s>(&'s i32);
impl<'s> S<'s> { #[unsafe(export_name = "s_get")] extern "C" fn get<'a: 'a>(&'a self) -> &'s i32 { self.0 } }
mod m { unsafe extern "C" { pub fn first_of(x: &[i32; 2]) -> &i32; pub fn s_get(s: *const u8) -> *const i32; } }
fn main() {
    let s = S(&5);
    assert_eq!(unsafe { (*m::first_of(&[7, 8]), *m::s_get(&raw const s as *const u8)) }, (7, *s.get()));
}
