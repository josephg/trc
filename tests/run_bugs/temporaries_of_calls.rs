// Which temporaries a `let` keeps: those of `Some(&x)`, but not of `<Option<_>>::Some(&x)`, `Alias::A(&x)`, `[&x; 1]` or `&(&x, 1).0`.
#![allow(warnings)]
struct R(u32);
impl Drop for R { fn drop(&mut self) { print!("{} ", self.0); } }
enum E<T> { A(T), B { x: T } }
type Al<T> = E<T>;
enum P { A(*const R), B { x: *const R } }
struct Q(*const R);
impl P { fn own() { let _x = Self::A(&R(1)); print!("end "); let _y = Self::B { x: &R(2) }; println!("end"); } }
impl Q { fn own() { let _x = Self(&R(1)); println!("end"); } }
macro_rules! kept { ($($name:literal: $e:expr;)*) => { $({ print!("{}: ", $name); let _x = $e; print!("end "); } println!();)* } }
fn main() {
    kept! {
        "plain": Some(&R(1));
        "path": ::std::option::Option::Some(&R(1));
        "type": <Option<_>>::Some(&R(1));
        "alias": Al::A(&R(1));
        "alias with arguments": Al::<_>::A(&R(1));
        "fields of an alias": Al::B { x: &R(1) };
        "array": [&R(1)];
        "repeat": [&R(1); 1];
        "tuple": (&R(1), 2);
        "field of a tuple": &(&R(1), 2).0;
        "behind a pointer": &*&R(1);
        "tuple behind one": &*&(&R(1), 2);
        "call behind one": &*&Some(&R(1));
    }
    P::own(); println!();
    Q::own(); println!();
}
