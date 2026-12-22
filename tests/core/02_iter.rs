extern "C" { fn putchar(c: i32) -> i32; }
fn put(c: u8) { unsafe { putchar(c as i32); } }
fn dig(n: u64) { if n >= 10 { dig(n / 10); } put(b'0' + (n % 10) as u8); }
fn pr(n: i64) { if n < 0 { put(b'-'); dig((n as u64).wrapping_neg()); } else { dig(n as u64); } put(b' '); }
fn pb(b: bool) { pr(b as i64); }
fn nl() { put(b'\n'); }
fn main() {
    let a = [3, 1, 4, 1, 5, 9, 2, 6];
    for x in a.iter() { pr(*x as i64); } nl();
    for x in &a { pr(*x as i64 + 1); } nl();
    let mut b = a;
    for x in b.iter_mut() { *x *= 2; }
    for x in &mut b { *x += 1; }
    for (i, x) in b.iter().enumerate() { if i == 6 { break; } if *x == 3 { continue; } pr(i as i64 * 100 + *x as i64); } nl();
    for i in (0..5).rev() { pr(i); } nl();
    for (x, y) in a.iter().zip(b.iter()) { pr((x + y) as i64); } nl();
    let s: i32 = a.iter().map(|x| x * 2).filter(|x| *x > 4).sum(); pr(s as i64);
    let s: i32 = a.iter().copied().take(3).chain(10..13).sum(); pr(s as i64);
    pr(a.iter().fold(0, |m, x| m * 2 + x) as i64);
    pr(a.iter().skip(2).count() as i64); pr(*a.iter().max().unwrap() as i64); pr(a.iter().min().copied().unwrap_or(0) as i64); nl();
    pb(a.iter().any(|x| *x == 9)); pb(a.iter().all(|&x| x < 9)); pr(a.iter().position(|&x| x == 5).unwrap() as i64); nl();
    let mut it = a.iter().peekable(); let mut n = 0;
    while let Some(x) = it.next() { if let Some(y) = it.peek() { if **y > *x { n += 1; } } } pr(n); nl();
    let r = 2..6; pb(r.contains(&3)); pr(r.start); for i in r { pr(i); } for i in (1..=4).filter(|x| x % 2 == 0) { pr(i); } nl();
    pr(a.iter().filter_map(|&x| if x > 3 { Some(x * x) } else { None }).sum::<i32>() as i64);
    let mut c = 0; (0..10).for_each(|x| c += x); pr(c); nl();
}
