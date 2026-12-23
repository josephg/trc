// flags: -C debug-assertions=no -C overflow-checks=yes
fn main() {
    debug_assert!(false);
    println!("no assertions");
    let r = std::hint::black_box(255u8).checked_add(1);
    println!("{r:?}");
    if r.is_some() { println!("{}", std::hint::black_box(255u8) + 1); }
}
