trait G1<T> {}
fn f<T>(x: [T; 2]) where [T; 2]: G1<&u8> {} fn main() {}
