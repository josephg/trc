// Until edition 2024 `set_var` may be called without `unsafe`.
fn main() { std::env::set_var("DERUST_TEST_X", "1"); println!("{:?}", std::env::var("DERUST_TEST_X")); std::env::remove_var("DERUST_TEST_X"); }
