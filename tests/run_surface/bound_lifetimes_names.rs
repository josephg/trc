use std::any::type_name;
struct P<'a, T>(&'a T);
trait Tr<'a, T> { fn f(&self) -> &'a T; }
fn t<T: ?Sized>() { println!("{}", type_name::<T>()); }
type Al = fn(&'static u8, &u8);
fn g<T>() { t::<fn(T, &u8)>(); t::<dyn Fn(&u8, T)>(); }
fn main() {
    t::<dyn for<'c> Fn(&'c u8) + 'static>(); t::<fn(Box<dyn Fn(&u8)>)>(); t::<fn(&dyn Fn(&u8) -> &u8)>(); t::<fn(&(dyn Send + 'static))>();
    t::<fn(&dyn Send)>(); t::<fn(&mut dyn Send, &&u8)>();
    t::<fn(&'static u8) -> &'static u8>(); t::<fn(&u8, &'static u8, [&str; 2]) -> Option<(u8, &'static u8)>>();
    t::<for<'a> fn(fn(&'a u8, &u8))>(); t::<Al>(); t::<fn(Al, &u8)>(); t::<unsafe extern "C" fn(*const &u8, &mut &'static [u8])>();
    g::<&'static u8>(); g::<u8>(); g::<fn(&u8)>();
    t::<for<'a> fn(P<'a, &'static u8>, P<&u8>)>(); t::<dyn for<'a> Tr<'a, &'a u8>>(); t::<dyn Tr<'static, &'static u8>>();
}
