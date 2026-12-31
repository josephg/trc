trait Outer<'a> where Self: 'a { type Ty; } trait Inner {}
impl<'a> Outer<'a> for dyn Inner + 'a { type Ty = &'a (); }
fn f<'r>(x: <dyn Inner + 'r as Outer<'r>>::Ty) { g(x) }
fn g<'r>(x: <dyn Inner as Outer<'r>>::Ty) {}
