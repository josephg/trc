// Several values that become one type, where a later one changes the earlier: each is read where it stands.
use std::fmt::Debug;
fn plus(x: i32) -> i32 { x + 1 }
fn less(x: i32) -> i32 { x - 1 }
fn note(l: &mut Vec<u8>, n: u8) -> u8 { l.push(n); n }
fn by_match(n: u8, a: &mut i32, b: &i32) -> i32 { *match n { 0 => a, 1 => b, _ => &7 } }
fn by_if(c: bool, a: &mut i32, b: &i32) -> i32 { let r = if c { a } else if *b > 5 { b } else { &8 }; *r }
fn by_break(n: u8, a: &mut i32, b: &i32) -> i32 { let mut i = 0; *loop { if i == n { break a; } i += 1; if i == 2 { break b; } } }
fn by_label(c: bool, a: &mut i32, b: &i32) -> i32 { let r: &i32 = 'l: { if c { break 'l a; } let k = b; k }; *r }
fn by_closure(n: u8, a: &mut i32, b: &i32) -> i32 { let f = |n: u8| { if n == 0 { return plus as fn(i32) -> i32; } if n == 1 { return less; } let k = less; k }; f(n)(*a + *b) }
fn nested(n: u8, a: &mut i32, b: &i32) -> i32 { *match n { 0 => { let t = &mut *a; if *t > 0 { t } else { b } } 1 => { let k = b; k } _ => a } }
fn slices(n: u8, a: &[u8; 2], v: &Vec<u8>) -> Vec<u8> { match n { 0 => &a[..], 1 => a, _ => v }.to_vec() }
fn fns(n: u8) -> i32 { let f = match n { 0 => plus, 1 => less, _ => |x| x * 2 }; f(10) }
fn main() {
    for n in 0..3 {
        println!("{} {} {}", by_match(n, &mut 1, &2), by_if(n == 0, &mut 3, &(n as i32 * 4)), by_break(n, &mut 4, &5));
        println!("{} {} {} {}", by_label(n == 0, &mut 1, &2), by_closure(n, &mut 3, &4), nested(n, &mut 5, &6), fns(n));
        println!("{:?}", slices(n, &[1, 2], &vec![3]));
    }
    let (mut a, mut c, b) = (1, 2, 3);
    let r = &mut a; let l = [r, &mut c, &b]; println!("{l:?}");
    let r = &mut a; let l = [&b, r, if b == 3 { &c } else { &4 }]; println!("{l:?}");
    let r = &mut a; let k = match b { 3 => &5, _ => &6 }; let l = [r, &b, k]; println!("{l:?}");
    let r = &mut a; let s: Vec<[&i32; 2]> = vec![[r, &b]]; println!("{s:?}");
    let mut order = vec![]; let l = [&mut note(&mut order, 1), &note(&mut order, 2), &note(&mut order, 3)]; println!("{l:?}"); println!("{order:?}");
    let (p, q) = (String::from("p"), String::from("q")); let l = [&p, &q, &p]; let t = [&l[..], &[&p]]; println!("{t:?}");
    let mut x = 1; let l = [&mut x as &mut dyn Debug, &mut 2]; println!("{l:?}");
    let mut x = 1; let k = { let r = &mut x; [(r as &i32, 1), (&b, 2)] }; println!("{k:?}");
}
