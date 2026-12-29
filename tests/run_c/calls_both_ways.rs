// C fns called and defined: values of all kinds, any number of arguments, pointers to them, and what libc itself takes
// and gives by value.
use std::ffi::{c_char, c_double, c_int, c_long, c_void, CStr};

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
struct Div {
    quot: c_long,
    rem: c_long,
}
#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct Small(u8, u16);
#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct Floats(f32, f32, f32);
#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct Mixed(f64, i32);
#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct Large([u64; 5], u8);

extern "C" {
    fn ldiv(a: c_long, b: c_long) -> Div;
    fn abs(x: c_int) -> c_int;
    fn snprintf(to: *mut c_char, size: usize, format: *const c_char, ...) -> c_int;
    fn qsort(base: *mut c_void, count: usize, size: usize, by: extern "C" fn(*const c_void, *const c_void) -> c_int);
    fn strtod(text: *const c_char, end: *mut *mut c_char) -> c_double;
}
extern "C" fn by_value(a: *const c_void, b: *const c_void) -> c_int {
    let (a, b) = unsafe { (*(a as *const i32), *(b as *const i32)) };
    a.cmp(&b) as c_int
}
extern "C" fn small(x: Small) -> Small {
    Small(x.0 + 1, x.1 * 2)
}
extern "C" fn floats(x: Floats, by: f32) -> Floats {
    Floats(x.0 * by, x.1 * by, x.2 * by)
}
extern "C" fn mixed(a: Mixed, n: u8, b: Mixed) -> Mixed {
    Mixed(a.0 + b.0 + n as f64, a.1 - b.1)
}
extern "C" fn large(mut x: Large, first: bool) -> Large {
    x.0[4] += first as u64;
    x.1 += 1;
    x
}
extern "C" fn many(a: u8, b: f32, c: i64, d: Small, e: f64, f: u32, g: i16, h: Large, i: u64, j: i8) -> f64 {
    a as f64 + b as f64 + c as f64 + d.1 as f64 + e + f as f64 + g as f64 + h.0[0] as f64 + i as f64 + j as f64
}
#[allow(improper_ctypes_definitions)]
extern "C" fn pair(x: &str, l: &[u8]) -> &'static [u8] {
    println!("{x} {l:?}");
    b"given"
}
extern "C" fn nothing(_: (), n: u8) {
    println!("nothing {n}")
}
extern "C-unwind" fn generic<T: std::fmt::Debug>(x: T) -> T {
    println!("generic {x:?}");
    x
}
struct Loud(u8);
impl Drop for Loud {
    fn drop(&mut self) {
        println!("drop {}", self.0)
    }
}
#[allow(improper_ctypes_definitions)]
extern "C" fn takes(x: Loud, y: Box<Loud>) -> Box<Loud> {
    println!("has {} {}", x.0, y.0);
    y
}
trait Speaks {
    extern "C" fn speak(&self, times: u8) -> u8;
}
impl Speaks for u8 {
    extern "C" fn speak(&self, times: u8) -> u8 {
        self * times
    }
}
fn main() {
    unsafe {
        println!("{:?} {}", ldiv(17, 5), abs(-4));
        let mut to = [0 as c_char; 64];
        let n = snprintf(to.as_mut_ptr(), 64, c"%d %s %.2f %c %ld".as_ptr(), -5, c"text".as_ptr(), 1.5f64, 'x' as c_int, 1i64 << 40);
        println!("{n} {:?}", CStr::from_ptr(to.as_ptr()));
        let print: unsafe extern "C" fn(*mut c_char, usize, *const c_char, ...) -> c_int = snprintf;
        let n = print(to.as_mut_ptr(), 64, c"%u-%g".as_ptr(), 7u32, 0.25);
        println!("{n} {:?}", CStr::from_ptr(to.as_ptr()));
        let mut l = [5, -1, 9, 3];
        qsort(l.as_mut_ptr().cast(), 4, 4, by_value);
        println!("{l:?} {}", strtod(c"2.5e3".as_ptr(), std::ptr::null_mut()));
    }
    println!("{:?} {:?}", small(Small(1, 2)), floats(Floats(1.0, 2.0, 3.0), 1.5));
    println!("{:?} {:?}", mixed(Mixed(1.0, 9), 3, Mixed(0.5, 4)), large(Large([1, 2, 3, 4, 5], 6), true));
    println!("{}", many(1, 2.5, -3, Small(0, 4), 5.25, 6, -7, Large([8; 5], 0), 9, 10));
    println!("{:?}", pair("text", &[1, 2]));
    nothing((), 3);
    generic("g");
    generic(Large([0; 5], 1));
    let back = takes(Loud(1), Box::new(Loud(2)));
    println!("back {}", back.0);
    let f: extern "C" fn(Mixed, u8, Mixed) -> Mixed = mixed;
    println!("{:?}", f(Mixed(2.0, 1), 1, Mixed(2.0, 2)));
    let all: [extern "C" fn(Small) -> Small; 2] = [small, small];
    println!("{:?}", all.iter().fold(Small(0, 1), |x, f| f(x)));
    println!("{:?}", [Small(3, 3)].map(small as extern "C" fn(Small) -> Small));
    println!("{}", 3u8.speak(4) + (&5u8 as &dyn Speaks).speak(2));
}
