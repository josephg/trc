// Two types that differ only in the use of an alias are one, also where that binds a lifetime.
use std::any::TypeId;
type Id<T> = T; type P<'a, T> = (T, &'a u8);
fn main() {
    assert!(TypeId::of::<for<'a> fn(&'a u8) -> Id<&'a u8>>() == TypeId::of::<for<'a> fn(&'a u8) -> &'a u8>());
    assert!(TypeId::of::<for<'a, 'b> fn(&'a u8, &'b u8) -> P<'b, &'a u8>>() == TypeId::of::<for<'a, 'b> fn(&'a u8, &'b u8) -> (&'a u8, &'b u8)>());
    assert!(TypeId::of::<for<'a, 'b> fn(&'a u8, &'b u8) -> P<'b, &'a u8>>() != TypeId::of::<for<'a, 'b> fn(&'a u8, &'b u8) -> (&'b u8, &'a u8)>());
    assert!(TypeId::of::<fn(Id<&u8>)>() == TypeId::of::<fn(&u8)>());
    assert!(TypeId::of::<fn(Id<&'static u8>)>() != TypeId::of::<fn(&u8)>());
    println!("ok");
}
