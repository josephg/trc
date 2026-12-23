trait Q {} impl Q for str {}
fn d(y: &(impl Q + ?Sized + Sized)) {}
fn main() { d("b"); }
