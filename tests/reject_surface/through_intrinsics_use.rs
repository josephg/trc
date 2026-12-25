use std::intrinsics::copy_nonoverlapping; //~ ERROR
fn main() {
    let mut x = 0;
    unsafe { copy_nonoverlapping(&1, &mut x, 1) }
}
