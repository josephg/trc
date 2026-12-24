// Also in a generic fn that nobody calls.
fn change<T: std::ops::Index<usize, Output = u8>>(mut t: T) {
    t[0] = 1; //~ ERROR
}

fn main() {}
