// flags: -g
// What a backtrace tells of each frame, fn, file, line and column, is what rustc's has. A frame of std for which that has no place, as it is optimised, is left out.
use std::{backtrace::Backtrace, fmt};
use std::cell::RefCell;
use std::collections::HashMap;
use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

#[inline(always)]
fn boom(v: &[u32], i: usize) -> u32 {
    v[i]
}

macro_rules! twice {
    ($e:expr) => {{
        let a = $e;
        let b = boom(&[1, 2], a);
        a + b as usize
    }};
}

struct Shown(usize);

impl fmt::Display for Shown {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if self.0 > 2 {
            None::<u32>
                .expect("nothing there");
        }
        write!(f, "{}", self.0)
    }
}

struct Loud(usize);

impl Drop for Loud {
    fn drop(&mut self) {
        println!("{}", Shown(self.0));
    }
}

fn generic<T: fmt::Display>(l: &[T], n: usize) -> String {
    let r: Vec<String> = l
        .iter()
        .map(|x| {
            format!("{}", x)
        })
        .collect();
    r[n].clone()
}

macro_rules! ces { ($a:block $b:block) => {{ fn runtime(n: usize) { $b } runtime(3) }}; }
macro_rules! cp {
    ($m:literal) => {
        ces!({ } {
            std::panic!($m)
        })
    };
    ($m:literal two) => {
        ces!({ } {
            std::println!("x");
            std::panic!($m, n = 3)
        })
    };
    (three) => {
        std::panic!("a {}", std::hint::black_box(3))
    };
}
trait Shape {
    fn area(&self) -> u32;
    fn twice(&self) -> u32 {
        self.area() * 2
    }
}
struct Square(u32);
impl Shape for Square {
    fn area(&self) -> u32 {
        let side = self.0;
        side
            .checked_mul(side)
            .unwrap()
    }
}
struct Bag<T> {
    items: Vec<T>,
}
impl<T: Copy + std::ops::Add<Output = T>> Bag<T> {
    fn sum(&self, from: usize) -> T {
        let mut r = self.items[from];
        for i in from + 1..=self.items.len() {
            r = r
                + self.items[i];
        }
        r
    }
}
impl<T> Drop for Bag<T> {
    fn drop(&mut self) {
        if self.items.len() == 3 {
            panic!("three");
        }
    }
}
async fn inner(n: u32) -> u32 {
    if n == 0 {
        panic!("zero");
    }
    n
}
async fn outer(n: u32) -> u32 {
    let a = inner(n + 1).await;
    a + inner(n).await
}
fn block_on<F: Future>(f: F) -> F::Output {
    let mut f = pin!(f);
    let mut cx = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(v) = f.as_mut().poll(&mut cx) {
            return v;
        }
    }
}
fn apply(f: impl Fn(u32) -> u32, x: u32) -> u32 {
    f(x)
}
fn sub(x: u32) -> u32 {
    x - 5
}
macro_rules! check {
    ($a:expr, $b:expr) => {
        check!(@ $a, $b, "differs")
    };
    (@ $a:expr, $b:expr, $m:literal) => {
        if $a != $b {
            panic!("{}: {}", $m, $a);
        }
    };
}
struct Holder {
    a: Bag<u8>,
    b: String,
}
fn nested(n: usize) -> usize {
    fn deep(n: usize) -> usize {
        let l = [1, 2, 3];
        l[n]
    }
    deep(n) + 1
}
fn run(n: usize) {
    match n {
        1 => {
            block_on(outer(0));
        }
        2 => {
            println!("{}", apply(sub, 3));
        }
        3 => {
            let b = Bag { items: vec![1u32, 2] };
            println!("{}", b.sum(0));
        }
        4 => {
            let s: &dyn Shape = &Square(1 << 20);
            println!("{}", s.twice());
        }
        5 => {
            check!(n, 6);
        }
        6 => {
            let h = Holder { a: Bag { items: vec![1, 2, 3] }, b: "x".into() };
            println!("{}{}", h.a.items.len(), h.b);
        }
        7 => {
            println!("{}", nested(n));
        }
        8 => {
            let c = RefCell::new(1);
            let _a = c.borrow_mut();
            let _b = c.borrow_mut();
        }
        9 => {
            let m: HashMap<&str, u32> = HashMap::new();
            println!("{}", m["x"]);
        }
        10 => {
            let v = vec![1, 2, 3];
            println!("{:?}", &v[n..]);
        }
        11 => {
            let s = "aäb";
            println!("{}", &s[..n - 9]);
        }
        12 => {
            let r: Result<u32, String> = Err("bad".into());
            let v = r
                .map(|x| x + 1)
                .expect("no value");
            println!("{v}");
        }
        13 => {
            let v: Vec<u32> = (0..5)
                .filter(|x| x % 2 == 0)
                .map(|x| 10 / (x - 2))
                .collect();
            println!("{v:?}");
        }
        14 => {
            let f: Box<dyn FnOnce(u32) -> u32> = Box::new(|x| x - 9);
            println!("{}", f(3));
        }
        15 => unreachable!(),
        16 => todo!(),
        17 => {
            let x = n as u8;
            assert!(x == 3);
        }
        18 => {
            assert_ne!(n, 18);
        }
        19 => {
            let mut v = vec![Box::new(1)];
            v.remove(n);
        }
        20 => {
            let x = twice!(n - 18);
            println!("{x}");
        }
        21 => {
            let _l = Loud(n);
            println!("two");
        }
        22 => {
            generic(&[Shown(1), Shown(7)], 0);
        }
        23 => {
            let mut v = vec![3, 1, 2];
            v.sort_by(|a, b| {
                if *a == 1 { panic!("one {}", a) }
                a.cmp(b)
            });
        }
        24 => {
            std::thread::spawn(|| {
                let v: Vec<u32> = Vec::new();
                let s = v.iter().sum::<u32>();
                assert_eq!(s, 1, "sum");
            }).join().unwrap();
        }
        25 => {
            let d = n - 25;
            println!("{}", 10 /
                d);
        }
        26 => cp!("a"),
        27 => cp!("a {n}" two),
        28 => {
            let v = [1, 2];
            println!("{}", 1 + (v[n]));
        }
        _ => {
            let x: i32 = 0;
            println!("{}", x.abs() - i32::MAX - 2);
        }
    }
}
fn show(text: &str) {
    let mut lines = text.lines().map(str::trim).skip_while(|l| !l.ends_with("rust_begin_unwind")).peekable();
    while let Some(l) = lines.next() {
        let name = l.split_once(": ").map_or(l, |x| x.1);
        let Some(place) = lines.next_if(|l| l.starts_with("at ")) else { continue };
        let place = place.rsplit_once("library/").or(place.rsplit_once('/')).map_or(place, |x| x.1);
        // What rustc's std is compiled with leaves these out.
        if ["do_panic", "assert_failed_inner", "slice_error_fail_rt"].iter().any(|x| name.contains(x)) { continue; }
        // The rustc of the test machine with Linux is 1.100.0, whose std has other lines.
        if place.contains("backtrace_lines") || cfg!(target_os = "macos") {
            println!("  {name} at {place}");
        } else if !name.contains("fmt") {
            println!("  {name} at {}", place.split(':').next().unwrap());
        }
        // Behind this is what a short backtrace leaves out.
        if name.ends_with("::main") || name.contains("__rust_begin_short_backtrace") { break; }
    }
}
fn main() {
    if cfg!(target_family = "wasm") { return; }
    std::panic::set_hook(Box::new(|p| {
        println!("{}", p.location().unwrap());
        show(&Backtrace::force_capture().to_string());
    }));
    for n in 1..30 {
        println!("{n}");
        let _ = std::panic::catch_unwind(|| run(n));
    }
}
