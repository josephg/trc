//! `impl Trait + ?Sized` need not have a size, so it cannot become `dyn Trait`.
trait Trait {}
impl Trait for u32 {}
fn sized() -> Box<impl Trait> { Box::new(1u32) }
fn copied() -> Box<impl Trait + ?Sized + Copy> { Box::new(1u32) }
fn open() -> Box<impl Trait + ?Sized> { Box::new(1u32) }
fn main() {
    let _: Box<dyn Trait> = sized();
    let _: Box<dyn Trait> = open(); //~ ERROR the size for values of type
    let _: Box<dyn Trait> = copied();
}
