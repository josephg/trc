const fn first<T: Copy>(t: [T; 1]) -> T { t[0] }
fn main() { let _: [&'static str; first([1])] = ["hi"]; }
