trait Q<T> { type A; }
fn a(_: impl Into<impl Copy>) {} //~ ERROR E0666
fn b(_: impl Fn(impl Copy)) {} //~ ERROR E0562
fn c(_: fn(impl Copy)) {} //~ ERROR E0562
fn d(_: impl Fn() -> impl Copy) {} //~ ERROR E0562
fn e() -> fn() -> impl Copy { || () } //~ ERROR E0562
fn f(_: impl Q<(), A = <() as Q<impl Copy>>::A>) {} //~ ERROR E0562
fn g(_: impl Q<u8, A = impl Into<impl Copy>>) {} //~ ERROR E0666
extern "C" { fn h(x: impl Copy); } //~ ERROR E0562
impl<T> Q<T> for () { type A = u8; }
fn main() {}
