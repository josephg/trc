// lifetime

 pub struct P<'a, 'b>(&'a [u8], &'b [u8]); pub trait Tk { type Out; fn first(self) -> Self::Out; fn second(self) -> Self::Out; fn both(&self) -> Option<Self::Out>; } pub trait Up { type Of; fn up(self) -> Self::Of; } pub trait Fam<'a, T> { type Sl; } pub trait Ml: Sized { type It; type Fs: for<'a> Fam<'a, Self::It>; fn gs<'a>(s: &mut <Self::Fs as Fam<'a, Self::It>>::Sl) -> Self::It; } impl<'a, 'b> Fam<'a, &'b u8> for P<'b, 'b> { type Sl = &'a [u8]; } pub struct Cl<'b, T>(&'b T);
fn f() {} impl<'a, 'b> Up for P<'a, 'b> { type Of = &'a [u8]; fn up(self) -> Self::Of { self.1 } } //~ ERROR
fn main() {}
