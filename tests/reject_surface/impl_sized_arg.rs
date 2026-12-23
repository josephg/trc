trait Q {} impl Q for str {}
fn d(l: impl Iterator<Item = u8>, x: &(impl Q), y: &(impl Q + ?Sized)) {}
fn main() { d([1u8].into_iter(), "a", "b"); }
