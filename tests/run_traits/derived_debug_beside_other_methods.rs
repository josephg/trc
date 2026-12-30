// What `derive(Debug)` writes names the methods of the builders by their paths.
trait Access {
    fn field(&self, _: impl Sized, _: impl Sized) {
        panic!("got into Access::field");
    }
    fn finish(&self) -> Result<(), std::fmt::Error> {
        panic!("got into Access::finish");
    }
    fn debug_struct(&self, _: impl Sized, _: impl Sized) {
        panic!("got into Access::debug_struct");
    }
}
impl<T> Access for T {}
#[derive(Debug)]
struct Foo {
    bar: Bar,
    long: [u8; 3],
}
#[derive(Debug)]
struct Bar(u8, &'static str);
fn main() {
    let foo = Foo { bar: Bar(1, "x"), long: [1, 2, 3] };
    println!("{foo:?} {foo:#?}");
}
