// flags: -C panic=unwind
fn main() { println!("{}", std::panic::catch_unwind(|| [1][std::hint::black_box(1)]).is_err()); let r: Result<u8, i32> = Err(3); println!("{}", r.unwrap()); }
