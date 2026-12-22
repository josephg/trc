extern "C" { fn putchar(c: i32) -> i32; }
fn num(n: isize) { if n < 0 { unsafe { putchar(45); } num(-n); return; } if n > 9 { num(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
fn p(n: isize) { num(n); unsafe { putchar(10); } }
struct D(isize); impl Drop for D { fn drop(&mut self) { p(self.0); } }
fn a(x: isize) -> isize { match (x, 1isize) { (1, _) => if x == 1 { 10 } else { 20 } (2, _) => { 30 } (3, _) => match x { 3 => 5, _ => 6 } (4, _) => unsafe { 7 } (5, _) => loop { break 8; } (6, _) => if x > 1 { D(1) } else { D(2) }.0, (7, _) => { D(3) }.0 + 4, _ => 9 } }
fn b(x: &isize) { match x { &1 => while true { break; } &2 => for _ in 0..2 { p(1); } &3 => 'l: loop { break 'l; } &4 => { p(4) } -5 => if let 1 = *x { p(3) } else if *x == -5 { p(5) } else { p(6) } _ => () } }
fn main() { for i in 0..9 { p(a(i)); } for i in 0..5 { b(&i); } b(&-5); let d = match 1 { 1 => if true { D(100) } else { D(200) } _ => D(300) }; p(d.0); }
