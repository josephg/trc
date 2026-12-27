// What a struct or enum is applied to must have a size, also where only a value tells what that is.
struct Lent<'a, U>(&'a U);
struct Named<'a, U> {
    a: &'a U,
}
struct Boxed<U>(Box<U>);
enum Either<U> {
    One(Box<U>),
    None,
}
struct Relaxed<U: ?Sized>(Box<U>);

fn lent() {
    let _ = Lent("x");
    let _ = Lent(&[1u8, 2][..]);
    let _ = Named { a: "x" };
}

fn boxed(a: Box<str>, b: Box<dyn Send>, c: Box<str>) {
    let _ = Boxed(a);
    let _ = Boxed(b);
    let _ = Either::One(c);
}

fn right(a: Box<str>, b: Box<dyn Send>) {
    let _ = Relaxed(a);
    let _ = Relaxed(b);
    let _ = Boxed(Box::new(1));
    let _: Either<u8> = Either::None;
}

fn general<T: ?Sized>(a: Box<T>) {
    let _ = Boxed(a);
}

fn main() {}
