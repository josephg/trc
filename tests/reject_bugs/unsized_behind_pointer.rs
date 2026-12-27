// A parameter of a type needs a size also where the type only has a pointer to it, whoever finds out what it is.
struct Ref<'a, T>(&'a T);
struct Named<'a, T> {
    of: &'a T,
}
struct Raw<T>(*const T);
struct Boxed<T>(Box<T>);
enum Either<'a, T> {
    Is(&'a T),
    No,
}
union Overlaid<'a, T> {
    of: &'a T,
}
fn tuple(x: &str) {
    let _ = Ref(x); //~ ERROR cannot be known at compilation time
}
fn named(x: &[u8]) {
    let _ = Named { of: x }; //~ ERROR cannot be known at compilation time
}
fn raw(x: *const dyn Send) {
    let _ = Raw(x); //~ ERROR cannot be known at compilation time
}
fn boxed(x: Box<str>) {
    let _ = Boxed(x); //~ ERROR cannot be known at compilation time
}
fn variant(x: &str) {
    let _ = Either::Is(x); //~ ERROR cannot be known at compilation time
}
fn overlaid(x: &str) {
    let _ = Overlaid { of: x }; //~ ERROR cannot be known at compilation time
}
fn parameter<T: ?Sized>(x: &T) {
    let _ = Ref(x); //~ ERROR cannot be known at compilation time
}
fn as_function(x: Option<&str>) {
    let _ = x.map(Ref); //~ ERROR cannot be known at compilation time
}
struct Relaxed<'a, T: ?Sized>(&'a T);
struct Elements<'a, T, const N: usize>(&'a [T], [u8; N]);
fn right<T, U: ?Sized + AsRef<str>>(x: &T, y: &U) -> usize {
    let _ = (Ref(x), Ref(&y), Named { of: &1 }, Raw(x), Either::Is(x), Either::<u8>::No, Overlaid { of: &2 });
    let _ = (Relaxed("a"), Relaxed(y), Elements(&[1, 2][..], [0; 3]), Boxed(Box::new([1])));
    y.as_ref().len()
}
fn main() {
    println!("{}", right(&1, "ab"));
}
