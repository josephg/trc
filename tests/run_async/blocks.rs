// Async blocks and fns: control flow, operands that wait, references to locals of the body across an `.await`, generic bodies. `run` counts how often a future is pending.
use std::{future::*, pin::*, task::*}; struct Y<T>(u8, Option<T>); impl<T> Unpin for Y<T> {} impl<T> Future for Y<T> { type Output = T; fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<T> { if self.0 == 0 { Poll::Ready(self.1.take().unwrap()) } else { self.0 -= 1; Poll::Pending } } } fn y<T>(n: u8, t: T) -> Y<T> { Y(n, Some(t)) }
fn run<F: IntoFuture>(f: F) -> (u32, F::Output) { let mut f = pin!(f.into_future()); let mut cx = Context::from_waker(Waker::noop()); let mut n = 0; loop { if let Poll::Ready(x) = f.as_mut().poll(&mut cx) { return (n, x); } n += 1; } }
fn t0() { assert!(run(async { 5 }) == (0, 5)); }
fn t1() { let a = 3; assert!(run(async { a + 4 }) == (0, 7)); }
fn t2() { assert!(run(async { y(2, 9).await }) == (2, 9)); }
fn t3() { let k = 5; assert!(run(async move { let x = k * 2; let z = y(1, x).await; x + z + y(2, 1).await }) == (3, 21)); }
fn t4() { assert!(run(async { let mut s = 0; for i in 0..5 { s += y(i as u8, i).await; } s }) == (10, 10)); }
fn t5() { assert!(run(async { let a = [1, 2, 3, 4]; let r = &a; let x = y(1, 2).await; r[x as usize] + a[0] }) == (1, 4)); }
fn t6() { assert!(run(async { let a = (1u8, 2u64, "abc"); y(1, 0).await; (a.2, a.1, a.0) }).1 == ("abc", 2, 1)); }
fn t7() { assert!(run(async { if y(1, 2).await == 2 { return 7u64; } 8 }) == (1, 7)); }
fn t8() { assert!(run(async { let x = async { y(1, 2).await + 1 }; x.await + async { y(3, 4).await }.await }) == (4, 7)); }
fn t9() { assert!(run(async { y(1, 2).await; }) == (1, ())); }
fn t10() { let mut n = 0; run(async { n += y(1, 2).await; n += 1; }); assert!(n == 3); }
fn t11() { assert!(run(async { let mut v = [0u8; 9]; let i = y(1, 3).await; v[i] = y(2, 7).await; v[i + 1] ^= y(1, 5).await; (v, y(1, 1.5f32).await + y(1, 2.0).await) }).1 == ([0, 0, 0, 7, 5, 0, 0, 0, 0], 3.5)); }
fn t12() { async fn f(a: i32, mut b: u8) -> i32 { b += 1; let x = y(b, a).await; x + b as i32 } assert!(run(f(3, 1)) == (2, 5)); }
fn t13() { async fn f((a, b): (i32, u64), _: [u8; 9], c: &str) -> (u64, usize) { let x = y(1, a).await; (b + x as u64, c.len()) } assert!(run(f((3, 1), [1; 9], "ab")) == (1, (4, 2))); }
fn t14() { async fn g<T: Copy>(t: T, n: u8) -> (T, T) { y(n, ()).await; let u = t; y(n, ()).await; (t, u) } assert!(run(g((1u8, 2u64), 2)) == (4, ((1, 2), (1, 2)))); assert!(run(g("a", 0)) == (0, ("a", "a"))); }
fn t15() { async fn h() {} async fn k() -> Result<u8, i8> { h().await; let x: Result<u8, i8> = y(1, Err(3)).await; let z = x?; Ok(z + 1) } assert!(run(k()) == (1, Err(3))); }
fn t16() { async fn p<F: Future>(f: F) -> F::Output { f.await } assert!(run(p(p(p(y(3, 4))))) == (3, 4)); }
fn t17() { struct S(i32); impl S { async fn m(&mut self, n: i32) -> i32 { self.0 += y(1, n).await; self.0 } async fn new() -> S { S(4) } } let mut s = run(S::new()).1; assert!(run(s.m(3)) == (1, 7) && s.0 == 7); }
fn t18() { async fn sum(a: &[i32]) -> i32 { let mut s = 0; for x in a { s += *x; y(1, ()).await; } s } assert!(run(sum(&[1, 2, 3])) == (3, 6)); }
fn t19() { assert!(run(async { if false { return 3; } let x = 5u8; if x > 9 { return 4; } 7 }) == (0, 7)); }
fn t20() { assert!(run(async { let Some(x) = (Some(3)) else { return 4; }; x }) == (0, 3)); }
fn t21() { assert!(run(async { if y(1, true).await && y(2, true).await { return 4; } 5u8 }) == (3, 4)); }
fn t22() { assert!(run(async { let a = async { y(1, 2).await }; for i in 0..3 { if i > 1 { break; } y(1, ()).await; } if true { return a.await; } 5 }) == (3, 2)); }
fn t23() { assert!(run(async { let mut n = 0; ({ n = 3; 5 }) + 1 }) == (0, 6)); }
fn t24() { assert!(run(async { let mut a = 3; a = 4; if y(1, true).await { 1 } else { 2 } }) == (1, 1)); }
fn t25() { assert!(run(async { let x = 2; async { if x > 1 { 1 } else { 2 } }.await }) == (0, 1)); }
fn t26() { assert!(run(async { async { (3u8, 4) }.await.0 }) == (0, 3)); }
fn t27() { let x: i32 = { { let q = 1; { let _r = &q; } 5 } }; assert!(x == 5); }
fn t28() { fn g(){} fn f() -> u64 { if let v @ 0..=5 = 3u64 { g(); } 5 } assert!(f() == 5); }
fn t29() { let c = || { if let v @ 0..=5 = 3u64 { let _ = v; } 5 }; assert!(c() == 5); }
fn t30() { assert!(run(async { if let v @ 0..=5 = 3u64 { let _ = v; } 5 }) == (0, 5)); }
fn t31() { assert!(run(async { match y(1, 2).await { v => { let _ = v; } } 5 }) == (1, 5)); }
fn t32() { assert!(run(async { match 3 { v => { let _ = v; } } let z = 4; z }) == (0, 4)); }
fn t33() { let c = || { match 3 { v => { let _ = v; } } let z = 4; z }; assert!(c() == 4); }
fn t34() { async fn f(k: i32) -> u8 { let z = { match k { v => { let _ = v; } } 4u8 }; z } assert!(run(f(3)) == (0, 4)); }
fn t35() { assert!(run(async { while false { y(1, 2).await; } 5 }) == (0, 5)); }
fn t36() { assert!(run(async { if false { y(1, 2).await; } 5 }) == (0, 5)); }
fn t37() { assert!(run(async { loop { if true { break; } y(1, 2).await; } 5 }) == (0, 5)); }
fn t38() { assert!(run(async { if true { return 5; } y(1, 2).await }) == (0, 5)); }
fn t39() { assert!(run(async { while false { y(1, 2).await; let x = 3; let _ = x; } 5 }) == (0, 5)); }
fn t40() { assert!(run(async { if false { let Some(_) = (y(1, None::<i32>).await) else { return 9; }; } 5 }) == (0, 5)); }
fn t41() { assert!(run(async { if false { y(1, 3).await; } y(1, 5).await }) == (1, 5)); }
fn t42() { assert!(run(async { if false { let _ = (if false { 1 } else { 2 }, 4); y(1, 3).await; } y(1, 5).await }) == (1, 5)); }
fn t43() { assert!(run(async { if false { let _ = (y(1, true).await && y(1, true).await, 4); y(1, 3).await; } y(1, 5).await }) == (1, 5)); }
fn t44() { assert!(run(async { if false { if y(1, true).await { y(2, 3).await; } } y(1, 5).await }) == (1, 5)); }
fn t45() { assert!(run(async { if false { let a = y(1, Some(1)).await?; } Some(y(1, 5).await) }) == (1, Some(5))); }
fn t46() { assert!(run(async { let x = 0; ({ let _ = y(0, 4).await; { x } }) }) == (0, 0)); }
fn t47() { assert!(run(async { let x: (u8, u64) = { { match y(0, 4).await { v => { let _ = v; } } let _ = 4; } (1, 2) }; x }) == (0, (1, 2))); }
fn t48() { assert!(run(async { ({ match (match y(1, 0).await { _ => 1 }) { v => { let _ = v; } } 5u8 }) }) == (1, 5)); }
fn t49() { assert!(run(async { ({ let _ = 1; if let 0..=5 = 3u64 { } 5u8 }) }) == (0, 5)); }
fn t50() { assert!(run(async { ({ if let 0..=5 = std::cmp::max(3u64, y(0, 1u64).await) { let _ = (); } (5u8 + 1) }) }) == (0, 6)); }
fn t51() { async fn f(k: i32) -> u8 { if y(1, true).await { return 3; } y(0, 4).await } assert!(run(f(3)) == (1, 3)); }
fn t52() { async fn f(k: i32) -> u8 { if y(1, false).await { return 3; } 4 } assert!(run(f(3)) == (1, 4)); }
fn t53() { async fn f(k: i32) -> u8 { for i in 0..2 { y(1, 2).await; } 4 } assert!(run(f(3)) == (2, 4)); }
fn t54() { async fn f(k: i32) -> u8 { match y(1, 2).await { v => { let _ = v; } } 4 } assert!(run(f(3)) == (1, 4)); }
fn t55() { async fn f(k: i32) -> u8 { match k { 1 => { return 2; } _ => {} } match y(1, 2).await { v => { let _ = v; } } 4 } assert!(run(f(3)) == (1, 4)); }
fn t56() { async fn f(k: i32) -> u8 { if let v @ 0..=5 = k { let _ = v; } 4 } assert!(run(f(3)) == (0, 4)); }
fn t57() { async fn f(k: i32) -> u8 { let mut v: &str = y(0, y(1, "de").await).await; k as u8 + v.len() as u8 } assert!(run(f(3)) == (1, 5)); }
fn t58() { async fn f(k: i32) -> u8 { let Some(v) = (if y(1, k > 3).await { let _ = 1; None::<i32> } else { let v: Option<i32> = Some(7); y(2, v).await }) else { return 9; }; v as u8 } assert!(run(f(3)) == (3, 7)); assert!(run(f(4)) == (1, 9)); }
fn t59() { async fn f(k: i32) -> u8 { let Some(v) = (if async { k > 3 }.await { None::<i32> } else { let (a, mut b) = (32u8, 5u64); let mut v: Option<i32> = None::<i32>; { let (c, _) = &((5u8, 6), k); y(1, ()).await; let _ = c; } y(2, v).await }) else { return 9; }; v as u8 } assert!(run(f(3)) == (3, 9));  }
fn t60() { let c = |k: i32| -> u8 { let _ = (match (if false { let mut v1: &str = "de"; Some(77) } else { let mut v2: (u8, u64) = (50u8, 5u64); None }) { Some(x) => x, None => 4 }); 5 }; assert!(c(1) == 5); }
fn t61() { assert!(run(async { let _ = (match (if false { let mut v1: &str = "de"; Some(77) } else { None }) { Some(x) => x, None => 4 }); 5 }) == (0, 5)); }
fn t62() { async fn t() -> u64 { let _ = match Some(7) { _ => 93278000539322957699559047925u128 }; y(0, 8).await } assert!(run(t()) == (0, 8)); }
fn t63() { async fn t() -> u64 { let x = 7; let _ = x + 1u128; async { 8u64 }.await } assert!(run(t()) == (0, 8)); }
fn t64() { async fn t() -> u64 { let _ = match Some(7) { _ => 93278000539322957699559047925u128 }; let a = async { 8u64 }; 8 } assert!(run(t()) == (0, 8)); }
fn t65() { fn t() -> u64 { let _ = match Some(7) { _ => 93278000539322957699559047925u128 }; let a = async { 8u64 }; 8 } assert!(t() == 8); }
fn t66() { async fn t() -> u64 { let _ = match 7 { _ => 5u128 }; let a = async { 8u64 }; 8 } assert!(run(t()) == (0, 8)); }
fn t67() { async fn t() -> u64 { let _ = match 7 { _ => 5u128 }; 8 } assert!(run(t()) == (0, 8)); }
fn t68() { assert!(run(async { let a = 93278000539322957699559047925u128; let b = y(1, a).await; a == b }) == (1, true)); }
fn t69() { assert!(run(async { let mut a = 3u128; for i in 0..3u128 { a += y(1, i).await; } a as u8 }) == (3, 6)); }
fn t70() { assert!(run(async { let mut a = 3i128; for i in 0..3i128 { a += y(1, i).await + i; } let x = a * 2; y(1, 1).await; (x + a) as u8 }) == (4, 27)); }
fn t71() { assert!(run(async { let a = 3u128; let b = a + 1; let c = a * b; y(1, ()).await; (a ^ b ^ c) as u8 + y(1, 1).await }) == (2, 12)); }
fn t72() { assert!(run(async { let v = match y(1, 5).await { x if x > 9 => 1u128 << 90, _ => 2 }; y(1, ()).await; (v + 1) as u8 }) == (2, 3)); }
fn t73() { fn len(x: &&str) -> usize { x.len() } assert!(run(async { let mut a: &str = y(1, "de").await; let r = &mut a; y(1, ()).await; *r = "abc"; y(1, ()).await; len(&a) }) == (3, 3)); }
fn t74() { assert!(run(async { let a: &str = y(1, "de").await; let r = &a; y(1, ()).await; r.len() + a.len() }) == (2, 4)); }
fn t75() { async fn p<F: Future>(f: F) -> F::Output { f.await } async fn f(k: i32) -> i32 { let _ = match ({ let v = (50u8, 5u64); Some(77) }) { Some(v) if v > 9 => 353766504999416391864478992733u128 ^ 5u128, _ => 5u128 }; p(async { k + 1 }).await } assert!(run(f(1)) == (0, 2)); }
fn t76() { async fn p<F: Future>(f: F) -> F::Output { f.await } async fn f(k: i32) -> i32 { let _ = match Some(77) { Some(v) if v > 9 => 7u128 ^ 5u128, _ => 5u128 }; p(async { k + 1 }).await } assert!(run(f(1)) == (0, 2)); }
fn t77() { async fn f(k: i32) -> i32 { let _ = match ({ let v = (50u8, 5u64); Some(77) }) { Some(v) if v > 9 => 7u128 ^ 5u128, _ => 5u128 }; async { k + 1 }.await } assert!(run(f(1)) == (0, 2)); }
fn t78() { async fn p<F: Future>(f: F) -> F::Output { f.await } async fn f(k: i32) -> i32 { let _ = match ({ let v = (50u8, 5u64); Some(77) }) { Some(v) if v > 9 => 7u64 ^ 5, _ => 5u64 }; p(async { k + 1 }).await } assert!(run(f(1)) == (0, 2)); }
fn t79() { async fn p<F: Future>(f: F) -> F::Output { f.await } async fn f(k: i32) -> i32 { let v = (50u8, 5u64); p(async { k + 1 }).await } assert!(run(f(1)) == (0, 2)); }
fn t80() { async fn p<F: Future>(f: F) -> F::Output { f.await } async fn f(k: i32) -> i32 { let v = 5u128; p(async { k + 1 }).await } assert!(run(f(1)) == (0, 2)); }
fn main() { t0(); t1(); t2(); t3(); t4(); t5(); t6(); t7(); t8(); t9(); t10(); t11(); t12(); t13(); t14(); t15(); t16(); t17(); t18(); t19(); t20(); t21(); t22(); t23(); t24(); t25(); t26(); t27(); t28(); t29(); t30(); t31(); t32(); t33(); t34(); t35(); t36(); t37(); t38(); t39(); t40(); t41(); t42(); t43(); t44(); t45(); t46(); t47(); t48(); t49(); t50(); t51(); t52(); t53(); t54(); t55(); t56(); t57(); t58(); t59(); t60(); t61(); t62(); t63(); t64(); t65(); t66(); t67(); t68(); t69(); t70(); t71(); t72(); t73(); t74(); t75(); t76(); t77(); t78(); t79(); t80(); }
