// flags: -C debug-assertions=off -C overflow-checks=on
fn main() {
    debug_assert!(false);
    println!("no assertions");
    println!("{}", std::hint::black_box(255u8) + 1);
}
