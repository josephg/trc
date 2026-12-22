fn f<F>(f: F) where for<'a> &'a F: Copy + for<'b> Fn(&'b u8) {}
fn main() {}
