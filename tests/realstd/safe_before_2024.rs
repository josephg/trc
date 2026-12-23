// `set_var` and `remove_var` are unsafe since the edition 2024 only.
fn main() {
    std::env::set_var("DERUST_T", "1"); println!("{:?}", std::env::var("DERUST_T"));
    std::env::remove_var("DERUST_T"); println!("{:?}", std::env::var("DERUST_T"));
}
