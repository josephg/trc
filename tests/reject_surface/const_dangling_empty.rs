const W: &() = unsafe { //~ ERROR
    let y = ();
    &*(&y as *const ())
};
fn main() {}
