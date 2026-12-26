// lifetime

trait Qd { type It<'w, 's>; } trait Ro: Qd { fn rs<'w>(i: Self::It<'w, '_>) -> Self::It<'w, 'static>; } impl<T: 'static> Qd for &T { type It<'w, 's> = &'w T; }
fn d<'w, 'x>(i: <&'x u8 as Qd>::It<'w, '_>) -> <&'x u8 as Qd>::It<'static, 'w> { i } //~ ERROR
fn main() {}
