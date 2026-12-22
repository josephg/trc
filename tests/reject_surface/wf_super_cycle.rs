trait P: Copy {} trait C: P {} impl<T> P for T where T: C {} impl<T> C for T {} fn main() {}
