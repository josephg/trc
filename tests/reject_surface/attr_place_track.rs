// The attribute cannot be used on statics
#[track_caller] static X: u8 = 0; fn main() {}
