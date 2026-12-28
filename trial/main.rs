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
