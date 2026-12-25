// A macro that another one defines in a body, with the names that the outer one was given in its rules, as in matchit.
macro_rules! outer { ($s:ident, $n:ident, $w:lifetime) => {
    macro_rules! inner { () => { while let Some(x) = $s.pop() { $n += x; if x == 2 { continue $w; } } }; }
}; }
macro_rules! getter { ($v:ident) => { macro_rules! get { () => { $v }; } }; }
static V: u8 = 7;
fn main() {
    let (mut v, mut n) = (vec![1, 2, 3], 0);
    'walk: loop {
        outer!(v, n, 'walk);
        n += 10;
        if n > 100 { inner!(); }
        inner!();
        break;
    }
    getter!(V);
    println!("{n} {}", get!());
    { macro_rules! get2 { ($v:ident) => { macro_rules! got { () => { $v }; } }; } get2!(n); println!("{}", got!() + 1); }
}
