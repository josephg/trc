#[derive(Clone, Copy)] struct P { x: i32, y: i32 }
#[derive(Clone, Copy)] struct Big { a: u64, p: P, z: (u8, bool), t: [i32; 4] }
#[derive(Clone, Copy)] enum Shape { Dot, Line(u32), Rect { w: u32, h: u32 } }
#[derive(Clone, Copy)] enum Dir { N, E, S, W }
fn add(a: i32, b: i32) -> i32 { a + b }
fn collatz(mut n: u64) -> u32 { let mut c = 0; while n != 1 { if n % 2 == 0 { n /= 2 } else { n = 3 * n + 1 } c += 1; } c }
fn best(top: u64) -> (u64, u32) { let mut b = (1u64, 0u32); let mut i = 1; while i < top { let c = collatz(i); if c > b.1 { b = (i, c); } i += 1; } b }
fn sieve() -> usize { let mut a = [true; 1000]; let mut i = 2; let mut found = 0; while i < 1000 { if a[i] { found += 1; let mut k = i * i; while k < 1000 { a[k] = false; k += i; } } i += 1; } found }
fn area(s: Shape) -> u32 { match s { Shape::Dot => 0, Shape::Line(n) => n, Shape::Rect { w, h } if w == h => w * w, Shape::Rect { w, h } => w * h } }
fn turn(d: Dir) -> Dir { match d { Dir::N => Dir::E, Dir::E => Dir::S, Dir::S => Dir::W, Dir::W => Dir::N } }
fn walk(n: u32) -> P { let mut p = P { x: 0, y: 0 }; let mut d = Dir::N; let mut i = 0; loop { if i == n { break } match d { Dir::N => p.y += 1, Dir::E => p.x += 2, Dir::S => p.y -= 3, Dir::W => p.x -= 1 } d = turn(d); i += 1; } p }
fn bump(p: &mut P, by: i32) -> i32 { let old = p.x; p.x += by; p.y = old; old }
fn refs() -> i32 { let mut p = P { x: 5, y: 6 }; let a = bump(&mut p, 3); let q = &mut p; let b = bump(q, a); q.x += 1; a * 10000 + b * 100 + p.x + p.y }
fn swap(a: &mut u64, b: &mut u64) { let t = *a; *a = *b; *b = t; }
fn fib(n: u64) -> u64 { let mut a = 0; let mut b = 1; let mut i = 0; while i < n { swap(&mut a, &mut b); b += a; i += 1; } a }
fn rec(n: u64) -> u64 { if n < 2 { n } else { rec(n - 1) + rec(n - 2) } }
fn big(n: u8) -> Big { let mut b = Big { a: 7, p: P { x: 1, y: 2 }, z: (n, n > 3), t: [1, 2, 3, 4] }; let c = b; b.p.x = 100; b.t[2] = c.p.x + b.p.x; b.z.0 += c.z.0; b }
fn sum(b: Big) -> i64 { let mut s = b.a as i64 + b.p.x as i64 + b.p.y as i64 + b.z.0 as i64; if b.z.1 { s += 1000; } let mut i = 0; while i < 4 { s += b.t[i] as i64; i += 1; } s }
fn total(l: &[i32], n: usize) -> i32 { let mut s = 0; let mut i = 0; while i < n { s += l[i]; i += 1; } s }
fn find(l: &[i32; 5], x: i32) -> Option<usize> { let mut i = 0; let r = loop { if i >= 5 { break None; } if l[i] == x { break Some(i); } i += 1; }; r }
fn opt(o: Option<usize>) -> usize { match o { Some(n) if n > 2 => n * 10, Some(n) => n, None => 99 } }
fn swp() -> (i32, i32) { let a = 3; let b = 4; let (c, d) = (b, a); let x = if c > d { c - d } else { d - c }; (x, { let y = c; y * d }) }
fn order() -> i32 { let mut i = 1; let r = i + { i = 5; i } * { i += 1; i }; r + i }
fn labels() -> u32 { let mut n = 0; 'a: loop { let mut k = 0; loop { k += 1; if k == 7 { continue 'a; } n += k; if n > 100 { break 'a; } } } n }
fn over(n: u8) -> u8 { n + 200 }
fn at(l: [i32; 3], i: usize) -> i32 { l[i] }
fn bits(a: u32, b: u32) -> u32 { (a << 3 ^ b >> 1 | a & !b) as u8 as u32 + (-(b as i32) as i64 as u32 >> 28) }
fn logic(a: bool, b: bool, c: u8) -> bool { (a && c > 3 || !b) != (b && c < 10) }
fn matrix(n: u32) -> i64 { let mut a = [[1i64, 2, 3], [4, 5, 6], [7, 8, 10]]; let mut k = 0; while k < n { let mut r = [[0i64; 3]; 3]; let mut i = 0; while i < 3 { let mut j = 0; while j < 3 { let mut s = 0; let mut m = 0; while m < 3 { s += a[i][m] * a[m][j]; m += 1; } r[i][j] = s % 1000003; j += 1; } i += 1; } a = r; k += 1; } a[0][0] + a[1][2] * 7 + a[2][1] }
struct Loud(u32);
impl Drop for Loud { fn drop(&mut self) { log(self.0); } }
fn loud(n: u32) -> Loud { Loud(n) }
fn eat(l: Loud) -> u32 { let k = l.0; k + 1 }
fn keep(l: Loud) -> Loud { let m = Loud(l.0 + 100); m }
fn scopes(n: u32) -> u32 { let a = loud(1); { let b = loud(2); if n == 1 { return a.0 + b.0; } } let c = keep(a); let d = eat(loud(9)); let mut i = 0; loop { let e = loud(20 + i); if i == n { break; } i += 1; if e.0 > 100 { continue; } } c.0 + d }
struct Two { x: Loud, y: u8, z: Loud }
fn nest(n: u32) -> u32 { let t = Two { x: loud(30), y: 3, z: loud(31) }; let o = if n > 1 { Some(loud(40)) } else { None }; let r = match o { Some(l) => eat(l), None => 5 }; r + t.x.0 + t.y as u32 + t.z.0 }
fn log(n: u32) { print!("{n} "); }
fn main() {
    let arg: usize = std::env::args().nth(1).map_or(0, |x| x.parse().unwrap());
    if arg == 4 { for n in 0..4 { print!("[{}] ", scopes(n)); print!("[{}] ", nest(n)); } println!(); return }
    if arg == 1 { println!("{}", over(100)); return }
    if arg == 2 { println!("{}", at([1, 2, 3], 3)); return }
    if arg == 3 { let t = std::time::Instant::now(); let b = best(3_000_000); let u = t.elapsed(); let t = std::time::Instant::now(); let r = rec(38); let v = t.elapsed(); let t = std::time::Instant::now(); let m = matrix(3_000_000); let w = t.elapsed();
        println!("{b:?} {r} {m}"); eprintln!("TIME collatz {} rec {} matrix {} ms", u.as_millis(), v.as_millis(), w.as_millis()); return }
    println!("{} {} {:?} {}", add(2, 3), collatz(27), best(1000), sieve());
    println!("{} {} {} {}", area(Shape::Dot), area(Shape::Line(4)), area(Shape::Rect { w: 3, h: 3 }), area(Shape::Rect { w: 3, h: 5 }));
    let p = walk(11); println!("{} {} {} {} {}", p.x, p.y, refs(), fib(50), rec(20));
    println!("{} {} {}", sum(big(2)), sum(big(9)), total(&[1, 2, 3, 40], 4));
    let l = [4, 5, 6, 7, 8];
    println!("{} {} {} {:?}", opt(find(&l, 5)), opt(find(&l, 8)), opt(find(&l, 1)), swp());
    println!("{} {} {} {}", order(), labels(), bits(12345, 678), matrix(5));
    for a in [false, true] { for b in [false, true] { for c in [2, 5, 20] { print!("{} ", logic(a, b, c) as u8) } } } println!();
}
