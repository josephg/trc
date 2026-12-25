type Pair<T> where &T: Copy = (T, T); //~ ERROR

fn main() {}
