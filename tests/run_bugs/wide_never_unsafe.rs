// Types that turn out to be `u128` when a value that never comes is looked at in a body with `unsafe`.
fn number<T>(_: bool) -> Option<T> { None }
fn twice(x: u128) -> u128 {
    let mut sum = 0;
    let mut n = 1;
    while n < 5 {
        sum += n * n;
        n += 1;
    }
    if x == 7 { return 0 }
    let word = 5u64;
    sum + x + unsafe { *(&word as *const u64) } as u128
}
fn open(x: u128) -> Option<()> {
    let mut n = 1;
    n += 2;
    let z = [n];
    let same: u128 = z[0];
    let _ = number(false)?;
    unsafe { *(&same as *const u128) };
    None
}
fn main() { println!("{} {:?}", twice(3), open(1)); }
