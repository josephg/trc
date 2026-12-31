// The library tells the place of who calls it, also where a constant would have panicked with other words.
use std::cell::{Cell, RefCell};
use std::panic::catch_unwind;
fn one() -> usize { 1 }
fn main() {
    std::panic::set_hook(Box::new(|info| {
        let l = info.location().unwrap();
        println!("{}:{}:{}", l.file().rsplit('/').next().unwrap(), l.line(), l.column());
    }));
    let a = [0u8; 1];
    let _ = catch_unwind(|| a[one() + 1..].len());
    let _ = catch_unwind(|| a[one()..0].len());
    let _ = catch_unwind(|| a[..one() + 3].len());
    let _ = catch_unwind(|| "é"[one()..].len());
    let _ = catch_unwind(|| [1u8, 2].copy_from_slice(&a));
    let _ = catch_unwind(|| Vec::<u8>::new().remove(one()));
    let _ = catch_unwind(|| a.chunks(one() - 1).count());
    let _ = catch_unwind(|| 5u32.div_ceil(one() as u32 - 1));
    let _ = catch_unwind(|| 5i32.clamp(9, one() as i32));
    let _ = catch_unwind(|| char::from_digit(1, 40));
    let _ = catch_unwind(|| { let c = RefCell::new(1); let _b = c.borrow_mut(); let _ = c.borrow(); });
    let _ = catch_unwind(|| { let c = RefCell::new(1); let _b = c.borrow_mut(); c.replace(3); });
    let _ = catch_unwind(|| { let c = Cell::new(1); a.split_at(c.get() + 4).0.len() });
    let _ = catch_unwind(|| std::time::Duration::from_secs(1) - std::time::Duration::from_secs(2));
    let _ = catch_unwind(|| 0u32.ilog2());
    let _ = catch_unwind(|| "x".parse::<i32>().unwrap());
}
