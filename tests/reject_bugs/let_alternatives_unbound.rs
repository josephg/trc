// Also without a value each alternative binds all variables.
fn main() {
    let ((true, x, y) | (false, x, z)); //~ ERROR variable `y` is not bound in all patterns
    x = 1;
    y = 2;
}
