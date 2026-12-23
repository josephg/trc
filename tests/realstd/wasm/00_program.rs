// Without WASI: `println!` goes nowhere, a panic is a trap, and whoever calls `main` gets what the program ends with.
use std::{cell::RefCell, collections::{BTreeMap, HashMap, VecDeque}, fmt::Write, process::ExitCode, rc::Rc, sync::{Arc, Mutex, OnceLock, atomic::{AtomicU32, Ordering::*}}};
static N: AtomicU32 = AtomicU32::new(0); static WORD: OnceLock<String> = OnceLock::new();
thread_local! { static L: RefCell<Vec<u32>> = const { RefCell::new(vec![]) }; }
struct D(u32);
impl Drop for D { fn drop(&mut self) { N.fetch_add(self.0, SeqCst); } }
fn text() -> String {
    let mut s = String::new();
    let mut m = HashMap::new();
    for i in 0..1000u32 { *m.entry(i * i % 97).or_insert(0) += i; }
    let mut l: Vec<_> = m.into_iter().collect(); l.sort();
    write!(s, "{l:?} {:?} {:>8.3} {:e} {:#x}", l.iter().map(|x| (x.1, x.0)).collect::<BTreeMap<_, _>>(), 3.14159f64, 1e300, 255).unwrap();
    let q: VecDeque<_> = "eins zwei drei".split(' ').rev().map(str::to_uppercase).collect(); write!(s, "{q:?}").unwrap();
    { let _d = D(5); let r = Rc::new(D(7)); let _x = r.clone(); }
    let a = Arc::new(Mutex::new(vec![1u64])); for i in 1..90 { let mut a = a.lock().unwrap(); let n = a[i - 1] + if i > 1 { a[i - 2] } else { 0 }; a.push(n); }
    L.with_borrow_mut(|l| l.push(9));
    write!(s, "{:?} {} {} {:?} {:?}", a.lock().unwrap().last(), N.load(SeqCst), WORD.get_or_init(|| "once".into()), L.take(), "12x".parse::<i32>()).unwrap();
    write!(s, "{:?} {:?} {:?}", std::env::args().count(), std::env::var("HOME").is_err(), std::fs::read("x").map_err(|e| e.to_string())).unwrap();
    let big = vec![7u8; 3 << 20]; write!(s, "{}", big.iter().map(|b| *b as u64).sum::<u64>()).unwrap();
    s
}
#[no_mangle] pub extern "C" fn sum() -> u32 { text().bytes().fold(0, |h: u32, b| h.wrapping_mul(31).wrapping_add(b as u32)) }
#[no_mangle] pub extern "C" fn length() -> u32 { text().len() as u32 }
#[no_mangle] pub extern "C" fn panics(n: u32) -> u32 { let v = [1, 2, 3]; println!("before"); v[n as usize] }
#[no_mangle] pub extern "C" fn unwraps() -> u32 { None::<u32>.expect("nothing") }
#[no_mangle] pub extern "C" fn clock() -> u32 { std::time::Instant::now().elapsed().as_secs() as u32 }
#[no_mangle] pub extern "C" fn thread() -> u32 { std::thread::spawn(|| 1).join().unwrap() }
#[no_mangle] pub extern "C" fn spawn_fails() -> u32 { std::thread::Builder::new().spawn(|| 1).is_err() as u32 }
#[no_mangle] pub extern "C" fn exits() -> u32 { std::process::exit(3) }
fn main() -> ExitCode { println!("{}", text()); eprintln!("and this"); ExitCode::from(7) }
