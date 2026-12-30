// C's text and numbers, as a program that calls them sees it.
use std::ffi::*;
extern "C" {
    fn snprintf(to: *mut c_char, size: usize, format: *const c_char, ...) -> c_int;
    fn strtod(text: *const c_char, end: *mut *mut c_char) -> c_double;
    fn strtof(text: *const c_char, end: *mut *mut c_char) -> f32;
    fn strtol(text: *const c_char, end: *mut *mut c_char, base: c_int) -> c_long;
    fn strtoull(text: *const c_char, end: *mut *mut c_char, base: c_int) -> c_ulonglong;
    fn qsort(base: *mut c_void, count: usize, size: usize, by: extern "C" fn(*const c_void, *const c_void) -> c_int);
    fn bsearch(key: *const c_void, base: *const c_void, count: usize, size: usize, by: extern "C" fn(*const c_void, *const c_void) -> c_int) -> *mut c_void;
    fn strstr(a: *const c_char, b: *const c_char) -> *mut c_char;
    fn strrchr(a: *const c_char, b: c_int) -> *mut c_char;
    fn strncmp(a: *const c_char, b: *const c_char, n: usize) -> c_int;
    fn strncpy(a: *mut c_char, b: *const c_char, n: usize) -> *mut c_char;
    fn strcspn(a: *const c_char, b: *const c_char) -> usize;
    fn atoi(a: *const c_char) -> c_int;
    fn toupper(c: c_int) -> c_int;
}
macro_rules! p { ($f:literal $(, $a:expr)*) => {{ let mut b = [1 as c_char; 500]; let n = snprintf(b.as_mut_ptr(), 500, $f.as_ptr() $(, $a)*); println!("{n} [{}]", CStr::from_ptr(b.as_ptr()).to_str().unwrap()) }} }
extern "C" fn by(a: *const c_void, b: *const c_void) -> c_int { unsafe { (*(a as *const u16)).cmp(&*(b as *const u16)) as c_int } }
fn main() { unsafe {
    p!(c"%d %i %+d % d %5d|%-5d|%05d %.3d %5.3d %.0d", 5, -7, 8, 9, 42, 42, -42, 7, 7, 0);
    p!(c"%u %x %X %#x %#X %o %#o %#x %08x %-#8x|", 4000000000u32, 255u32, 255u32, 255u32, 255u32, 8u32, 8u32, 0u32, 48879u32, 17u32);
    p!(c"%hhd %hd %hhu %hu %lld %llu %llx %zu %ld", 300, 70000, 300, 70000, i64::MIN, u64::MAX, u64::MAX, 77usize, 1 as c_long);
    p!(c"%c|%3c|%-3c|%%|%s|%10s|%-10s|%.2s|%*.*s|", 'x' as c_int, 'y' as c_int, 'z' as c_int, c"text".as_ptr(), c"right".as_ptr(), c"left".as_ptr(), c"cut".as_ptr(), 6, 3, c"abcdef".as_ptr());
    for x in [0.0, -0.0, 1.0, 0.1, 1.5, 2.5, 123456789.125, 1e-5, 0.0001, 1e20, 999999.5, 99999.95, 1.7976931348623157e308, 5e-324, 2.2250738585072014e-308, f64::INFINITY, -f64::INFINITY, 1e100] {
        p!(c"%f|%.0f|%.3f|%10.2f|%-10.2f|%+010.1f|%#.0f", x, x, x, x, x, x, x);
        p!(c"%e|%.0e|%.3E|%15.2e|%#.0e", x, x, x, x, x);
        p!(c"%g|%.0g|%.3G|%#g|%.10g|%12g|%012g|% g", x, x, x, x, x, x, x, x);
        p!(c"%a|%.0a|%.3A|%20a|%020a|%#.0a", x, x, x, x, x, x);
    }
    let mut few = [9 as c_char; 5]; println!("{} {few:?}", snprintf(few.as_mut_ptr(), 4, c"%d".as_ptr(), 123456));
    println!("{}", snprintf(std::ptr::null_mut(), 0, c"%s %d".as_ptr(), c"long".as_ptr(), 1));
    let mut at = 0; p!(c"abc%n%d", &mut at as *mut c_int, 5); println!("{at}");
    for t in [c"2.5e3 x", c"  -17.25", c".5.", c"1e", c"1e+", c"0x1.8p3z", c"0x", c"-inf", c"INFINITYx", c"nan", c"abc", c"", c"1e999", c"1e-400", c"0x1p-1074", c"0x1.fffffffffffff8p0", c"0x1.fffffffffffff80001p0", c"0x3p-1075", c"12345678901234567890", c"+7e2"] {
        let mut end = std::ptr::null_mut(); let x = strtod(t.as_ptr(), &mut end); let y = strtof(t.as_ptr(), &mut end); println!("{t:?} {x:?} {y:?} {}", end.offset_from(t.as_ptr()));
    }
    for (t, b) in [(c"42abc", 10), (c" -0x1F", 0), (c"0x1F", 16), (c"077", 0), (c"zz", 36), (c"-9999999999999999999999", 10), (c"0xg", 0), (c"12", 2), (c"", 10), (c"9", 1)] {
        let mut end = t.as_ptr().cast_mut(); let x = strtol(t.as_ptr(), &mut end, b); let k = end.offset_from(t.as_ptr()); println!("{t:?} {b} {} {k} {}", x.clamp(i32::MIN as c_long, i32::MAX as c_long), strtoull(t.as_ptr(), &mut end, b));
    }
    let mut l: Vec<u16> = (0..200).map(|i| (i * 7919 % 1000) as u16).collect(); let mut m = l.clone(); m.sort(); qsort(l.as_mut_ptr().cast(), l.len(), 2, by); println!("{}", l == m);
    let k = m[77]; println!("{} {}", *(bsearch(&k as *const u16 as _, l.as_ptr().cast(), 200, 2, by) as *const u16) == k, bsearch(&1001u16 as *const u16 as _, l.as_ptr().cast(), 200, 2, by).is_null());
    let t = c"one two one"; println!("{} {} {} {}", strstr(t.as_ptr(), c"two".as_ptr()).offset_from(t.as_ptr()), strstr(t.as_ptr(), c"six".as_ptr()).is_null(), strrchr(t.as_ptr(), 'o' as c_int).offset_from(t.as_ptr()), strstr(t.as_ptr(), c"".as_ptr()).offset_from(t.as_ptr()));
    let mut b = [7 as c_char; 6]; strncpy(b.as_mut_ptr(), c"ab".as_ptr(), 5); println!("{b:?} {} {} {} {}", strncmp(c"abc".as_ptr(), c"abd".as_ptr(), 2), strcspn(t.as_ptr(), c" t".as_ptr()), atoi(c" 12x".as_ptr()), toupper('q' as c_int));
} }
