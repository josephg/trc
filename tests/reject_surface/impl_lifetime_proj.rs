trait R<'a> { type O; } impl<'a, T: 'a> R<'a> for T { type O = &'a T; } trait Q { type O; } impl<'b, T: 'b> Q for T { type O = <T as R<'b>>::O; } fn main() {}
