trait M<T: Copy> {} trait X {} impl<U, W: M<U>> X for (U, W) {} fn main() {}
