// lifetime

trait Qd { type It<'w, 's>; } trait Ro: Qd { fn rs<'w>(i: Self::It<'w, '_>) -> Self::It<'w, 'static>; } impl<T: 'static> Qd for &T { type It<'w, 's> = &'w T; }
fn b() {} impl<T: 'static> Ro for &mut T { fn rs<'w>(i: Self::It<'w, '_>) -> Self::It<'w, 'static> { i } } impl<T: 'static> Qd for &mut T { type It<'w, 's> = &'s T; } //~ ERROR
fn main() {}
