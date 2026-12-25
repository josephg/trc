// `T::Type` in the default of a later parameter, from a bound of `T` before or behind it.
trait Tr { type Type; }
impl Tr for u8 { type Type = String; }
struct A<T: Tr, U = T::Type>(T, U);
struct B<T, U = Vec<T::Type>>(T, U) where T: Tr;
trait Sub: Tr {}
impl Sub for u8 {}
struct C<T: Sub, U = (T::Type, u8)>(T, U);
fn main() {
    let a: A<u8> = A(1, "x".to_string());
    let b: B<u8> = B(1, vec!["y".to_string()]);
    let c: C<u8> = C(1, (String::from("z"), 2));
    println!("{} {} {:?} {} {}", a.1, a.0, b.1, b.0, c.1.0 + &c.0.to_string() + &c.1.1.to_string());
}
