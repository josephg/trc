// What programs use daily, by the list of what stopped real crates: adapters, cells, Duration, Wrapping, NonZero of 128 bits, C's types.
use std::{cell::*, num::*, time::Duration, iter, ops::*};
fn main() {
    let mut a = 1..=3; a.nth(1); println!("{a:?}"); a.nth(10); println!("{a:?} {:?}", a.next());
    let mut b = 250u8..=255; while let Some(_) = b.next() {} println!("{:?} {}", b.next(), b.is_empty()); let mut c = 'a'..='c'; c.next_back(); c.next_back(); c.next_back(); println!("{c:?}"); let mut z='\0'..='\0'; println!("{:?} {:?}", z.next_back(), z.next_back());
    let d = Duration::from_millis(1500); println!("{d:?} {} {}", d.as_secs(), d.subsec_nanos());
    let r = RefCell::new(5); *r.borrow_mut() += 1; println!("{r:?} {}", r.borrow()); let o: OnceCell<u32> = OnceCell::new(); println!("{} {:?}", o.get_or_init(|| 3), o);
    println!("{:?} {:?} {:?}", Wrapping(250u8) + Wrapping(10), Saturating(250u8) + Saturating(10), NonZeroU128::new(5).unwrap()); println!("{:?}", NonZeroI128::new(-5).unwrap());
    let v = vec![vec![1, 2], vec![3]]; println!("{:?}", v.iter().flatten().copied().collect::<Vec<i32>>()); println!("{:?}", v.iter().flat_map(|x| x.iter()).rev().collect::<Vec<_>>());
    println!("{:?}", iter::once(1).chain(iter::repeat(2).take(2)).chain(iter::from_fn(|| None)).collect::<Vec<_>>()); println!("{}", [1, 2, 3].iter().product::<i32>());
    let (e, f): (Vec<_>, Vec<_>) = (1..10).partition(|x| x % 2 == 0); println!("{e:?} {f:?}"); let (g, h): (Vec<&i32>, Vec<&i32>) = e.iter().zip(&f).unzip(); println!("{g:?} {h:?}");
    println!("{:?}", (1..5).try_fold(0i8, |a, x| a.checked_add(x))); println!("{:?}", [1, 2].iter().partial_cmp([1, 3].iter())); println!("{:?}", [1, 2, 3].iter().enumerate().rev().collect::<Vec<_>>()); println!("{:?}", [1, 2, 3].iter().zip([4, 5, 6]).rev().collect::<Vec<_>>());
    println!("{:?}", [1, 2, 3, 4, 5].chunks(2).map(|c| c.iter().sum::<i32>()).collect::<Vec<_>>()); println!("{:?}", [1, 2, 3].windows(2).collect::<Vec<_>>());
    let mut p = (1..6).peekable(); while let Some(x) = p.next_if(|x| *x < 3) { print!("{x} "); } println!("{:?}", p.peek()); println!("{:?}", (1..20).scan(0, |s, x| { *s += x; Some(*s) }).take_while(|x| *x < 30).step_by(2).collect::<Vec<_>>());
    println!("{:?} {:?}", ["aa", "b"].iter().min_by_key(|x| x.len()), ["aa", "b"].iter().max_by_key(|x| x.len()));
    println!("{:?} {:?} {:?}", Some(vec![1]).as_deref(), Some(Ok::<_, u8>(1)).transpose(), Some(1).zip(Some(2))); println!("{:?} {:?}", Ok::<&u8, ()>(&1).copied(), Err::<u8, u8>(1).or(Ok::<u8, u8>(2))); println!("{} {}", (3..).contains(&4), [1, 2].iter_mut().len());
    let m = [std::mem::MaybeUninit::<u8>::uninit(); 2]; println!("{m:?}"); let x: std::ffi::c_int = 5; let _: *const std::os::raw::c_void = &x as *const _ as *const _; println!("{:?}", std::pin::Pin::new(&mut Some(1)).as_pin_mut());
    fn sh<T: std::fmt::Display>() {} sh::<std::convert::Infallible>(); println!("{:?}", (0..3).cycle().skip(1).take(5).map(|x| x * 2).fuse().collect::<Vec<_>>());
    let mut w = [3, 1, 2]; w.sort_unstable_by(|a, b| b.cmp(a)); println!("{w:?}"); let mut w = vec!["b", "a"]; w.sort(); println!("{w:?} {:?}", w.binary_search(&"b"));
}
