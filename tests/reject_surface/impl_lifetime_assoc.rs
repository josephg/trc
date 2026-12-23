trait Q { type O; } struct H; impl<'a> Q for H { type O = &'a str; } fn main() {}
