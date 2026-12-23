trait R<'a> { type O; } impl<'a> R<'a> for u8 { type O = u8; } trait Q { type O; } impl<'b> Q for (<u8 as R<'b>>::O,) { type O = &'b u8; } fn main() {}
