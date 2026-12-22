// `#[default]` variants.
#[derive(Default, Debug, PartialEq, Clone, Copy)] enum A { X, #[default] Y, Z }
#[derive(Default, PartialEq, Clone)] enum B<T> { Some(T), #[allow(dead_code)] #[default] Nothing, Two(i64, T) }
#[derive(Default)] #[repr(i16)] enum C { #[cfg(any())] #[default] No, #[default] #[cfg(all())] M = -300, N = 7 }
#[derive(Default)] enum One { #[default] Only }
#[derive(Default)] struct S { a: A, b: B<NoDef>, c: (C, u8), o: One }
struct NoDef;
struct D(#[allow(dead_code)] u8); impl Drop for D { fn drop(&mut self) { panic!("no value") } }
#[derive(Default)] enum H { #[default] E, F(D) }
fn get<T: Default>() -> T { T::default() }
fn main() {
    let s = S::default();
    assert!(s.a == A::Y && matches!(s.b, B::Nothing) && s.c.0 as i32 == -300 && s.c.1 == 0 && matches!(s.o, One::Only));
    assert!(get::<A>() == A::Y && get::<B<i32>>() == B::Nothing && get::<Option<B<u8>>>().is_none() && !matches!(get::<H>(), H::F(_)));
    let _ = (A::X, A::Z, B::Some(1), B::Two(1, 1), C::N as u8, H::E, NoDef);
}
