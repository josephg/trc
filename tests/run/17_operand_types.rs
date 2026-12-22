// The type expected of `a == b` or `a as T` says nothing about `a`.
extern "C" {
    fn putchar(c: i32) -> i32;
}
fn say(n: u32) {
    if n > 9 {
        say(n / 10);
    }
    unsafe {
        putchar(48 + (n % 10) as i32);
    }
}
fn show(n: u32) {
    say(n);
    unsafe {
        putchar(10);
    }
}
const CC: u8 = if 1u32 == 1 { 7 } else { 8 };
fn main() {
    let mut n = 1u32;
    let c = n == 1;
    let b: bool = match n {
        1 => 1u8,
        _ => 2,
    } == 1;
    show(b as u32);
    let b: bool = c
        && match n {
            1 => 7u8,
            _ => 8,
        } != 8
        || !{ c };
    show(b as u32);
    let b: bool = -match n {
        1 => 7i8,
        _ => 8,
    } < 0;
    show(b as u32);
    let ch: char = if c { 65u8 } else { 66 } as char;
    show(ch as u32);
    let ch: char = 'a: loop {
        break 'a 66u8;
    } as char;
    show(ch as u32);
    if match n {
        1 => 5u16,
        _ => 6,
    } == 5
    {
        show(5);
    }
    while match n {
        1 => 2u8,
        _ => 9,
    } == 2
    {
        n += 1;
    }
    show(n);
    // These used to overflow at run time, in the type of the whole expression.
    let x: u8 = (200 + 100) as u32 as u8;
    show(x as u32);
    let x: u8 = (100 + 100 + 100) as i32 as u8;
    show(x as u32);
    let x: u8 = -1 as i32 as u8;
    show(x as u32);
    let x: u64 = 3_000_000_000 as u64 * 2;
    show((x >> 20) as u32);
    show(CC as u32);
}
