// The formatting macros and traits, compared with what rustc prints.
use std::fmt::{self, Binary, Debug, Display, Formatter, LowerExp, LowerHex, Octal, Pointer, UpperExp, UpperHex, Write};

struct P { x: i32, y: f64 }
impl Display for P { fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result { write!(f, "({}, {})", self.x, self.y) } }
impl Debug for P { fn fmt(&self, f: &mut Formatter) -> fmt::Result { f.debug_struct("P").field("x", &self.x).field("y", &self.y).finish() } }
impl LowerHex for P { fn fmt(&self, f: &mut Formatter) -> fmt::Result { LowerHex::fmt(&self.x, f) } }
struct Pad(&'static str);
impl Display for Pad { fn fmt(&self, f: &mut Formatter) -> fmt::Result { f.pad(self.0) } }
struct Opts;
impl Display for Opts { fn fmt(&self, f: &mut Formatter) -> fmt::Result { write!(f, "[{:?} {:?} {:?} {} {} {} {}]", f.width(), f.precision(), f.fill(), f.sign_plus(), f.sign_minus(), f.alternate(), f.sign_aware_zero_pad())?; match f.align() { Some(fmt::Alignment::Left) => f.write_str("<"), Some(fmt::Alignment::Right) => f.write_str(">"), Some(fmt::Alignment::Center) => f.write_str("^"), None => f.write_char('-') } } }

#[derive(Debug)] struct Unit;
#[derive(Debug)] struct Empty {}
#[derive(Debug, Clone, Copy)] struct T1(i32);
#[derive(Debug)] struct T3(i32, &'static str, Option<u8>);
#[derive(Debug)] struct S1 { a: u8 }
#[derive(Debug)] struct S5 { a: u8, b: char, c: (i32, bool), d: [u16; 3], e: Result<(), T1> }
#[derive(Debug)] struct S7 { a: u8, b: u8, c: u8, d: u8, e: u8, r#type: u8, g: S1 }
#[derive(Debug)] struct T6(u8, u8, u8, u8, u8, T1);
#[derive(Debug)] struct G<T: 'static, const N: usize> { v: [T; N], r: &'static T }
#[derive(Debug)] enum C { Red, Green, Blue = 9 }
#[derive(Debug)] enum E<'a, T: ?Sized> { None, One(i32), Two { a: &'a T, b: i64 }, Unit(), Rec(&'a E<'a, T>) }
#[derive(Debug)] struct Tail<T: ?Sized> { n: u32, t: T }
#[derive(Debug, Clone, Copy)] #[repr(C, packed)] struct Pk { a: u8, b: u32 }
#[derive(Debug)] #[allow(dead_code)] enum Never {}
fn gen<T: Debug + Display>(t: T) { println!("gen {t} {t:?} {:>8} {:08.2?}", t, t); }

struct Buf { b: [u8; 64], n: usize }
impl Write for Buf { fn write_str(&mut self, s: &str) -> fmt::Result { for c in s.bytes() { if self.n == 64 { return Err(fmt::Error); } self.b[self.n] = c; self.n += 1; } Ok(()) } }
fn side(n: i32) -> i32 { print!("<{n}>"); n }

fn main() {
    println!();
    println!("plain");
    println!("{{}} {{{}}}", 1);
    println!("{} {} {}", 1, "two", 'c');
    println!("{0} {1} {0} {name}", "a", "b", name = "n");
    let (w, p, v) = (10, 3, 3.14159f64);
    println!("{v} {v:?} {v:.2} {v:w$} {v:w$.p$} {v:<w$.p$}| {:.*} {:>4$} {:>width$}", 2, v, v, 7, 9, width = 6);
    println!("{:5}|{:<5}|{:>5}|{:^5}|{:*^7}|{:#>4}|{:é<4}|", 1, 2, 3, 4, 5, 6, 7);
    println!("{:5}|{:<5}|{:>5}|{:^5}|{:*^7}|{:.2}|{:5.1}|", "a", "b", "c", "d", "e", "fgh", "ijk");
    println!("{:+} {:+} {:05} {:05} {:+05} {:<05} {:#06x} {:#b} {:#o} {:X} {:#X}", 5, -5, 42, -42, 42, 42, 255, 5, 8, 255, 255);
    println!("{:x} {:X} {:o} {:b} {:x} {:b}", -1i8, -1i16, -1i8, -2i8, 0u8, 0);
    println!("{} {} {} {}", i8::MIN, i16::MIN, i32::MIN, i64::MIN);
    println!("{} {} {} {}", u8::MAX, u16::MAX, u32::MAX, u64::MAX);
    println!("{} {} {:x} {:?}", i128::MIN, u128::MAX, u128::MAX, 1u128 << 100);
    println!("{} {} {} {}", -7isize, 77usize, 0, 1234567);
    println!("{:e} {:E} {:e} {:.2e} {:e} {:e} {:e}", 1234, 1200u64, 0, 123456, 1.5, 0.00012, 1e100);
    println!("{} {} {} {} {}", 0.1 + 0.2, 1e21, 1e-7, 1.0, f64::MAX);
    println!("{:?} {:?} {:?} {:?} {:?} {:?}", 0.1 + 0.2, 1e21, 1e-7, 1.0, f64::MIN_POSITIVE, 1e16);
    println!("{} {:?} {} {:?} {:+} {}", f64::NAN, f64::INFINITY, -f64::INFINITY, -0.0, 1.0, f32::MAX);
    println!("{:.0} {:.0} {:.0} {:.1} {:.3} {:.20} {:8.3}|{:<8.3}|{:+08.2}|{:e}", 0.5, 1.5, 2.5, 0.25, 1e10, 0.1, 2.0f32, -2.0, 3.14159, 0.1f32);
    println!("{} {} {:?} {:?}", true, false, true, ());
    println!("{:>7} {:<7}| {:?} {:?} {:?}", true, false, 'a', '\'', '"');
    println!("{:?} {:?} {:?}", "tab\t nl\n q\" s' b\\ \u{1} \u{7f} é \u{200b} \u{1f600}", '\n', '\u{301}');
    println!("{:5}|{:<3}|{:^3}|{:>3}|", 'x', 'y', 'z', 'é');
    println!("{} {:?} {:#?}", P { x: 1, y: 2.5 }, P { x: 1, y: 2.0 }, P { x: -1, y: 0.5 });
    println!("{:x} {:#06x}", P { x: 255, y: 0. }, P { x: 255, y: 0. });
    println!("{:>6}|{:<6}|{:^6}|{:.1}|{}", Pad("ab"), Pad("ab"), Pad("ab"), Pad("ab"), Pad("ab"));
    println!("{} {:5} {:<+5.2} {:#} {:-^08} {:>5$}", Opts, Opts, Opts, Opts, Opts, 3);
    println!("{:?} {:?} {:?} {:?} {:?}", Unit, Empty {}, T1(-3), T3(1, "x", Some(2)), S1 { a: 1 });
    let s = S5 { a: 1, b: 'b', c: (-1, true), d: [1, 2, 3], e: Err(T1(4)) };
    println!("{:?}\n{:#?}\n{:x?} {:02X?}", s, s, s.d, s.d);
    println!("{:?}\n{:#?}", S7 { a: 1, b: 2, c: 3, d: 4, e: 5, r#type: 6, g: S1 { a: 7 } }, T6(1, 2, 3, 4, 5, T1(6)));
    println!("{:?}", G { v: [T1(1), T1(2)], r: &T1(3) });
    println!("{:?} {:?} {:?} {:>7?}|", C::Red, C::Green, C::Blue, C::Red);
    let a: E<str> = E::Two { a: "s", b: 1 << 40 };
    println!("{:?} {:?} {:?} {:?} {:?}\n{:#?}", E::<u8>::None, E::<u8>::One(5), a, E::<i32>::Unit(), E::Rec(&a), E::Rec(&a));
    let t: &Tail<[i32]> = &Tail { n: 1, t: [1, 2, 3] };
    let d: &Tail<dyn Debug> = &Tail { n: 2, t: Some("dyn") };
    println!("{:?} {:?} {:?}", t, d, Pk { a: 1, b: 2 });
    println!("{:?} {:?} {:?} {:?}", (1,), (1, "a", 2.5), [[1, 2], [3, 4]], &[""; 0]);
    println!("{:?} {:?} {:#?}", Some(Some(1)), None::<i32>, Some([1, 2]));
    println!("{:?} {:?} {:?} {:?}", 1..2, ..=3, .., (1..=2, std::cmp::Ordering::Less));
    println!("{:?} {:?}", std::cell::Cell::new(5), std::num::NonZeroU8::new(3));
    println!("{:?} {:?}", "x".parse::<i32>(), "300".parse::<u8>().unwrap_err());
    println!("{} | {}", "".parse::<i32>().unwrap_err(), "x".parse::<bool>().unwrap_err());
    println!("{:?} {}", std::str::from_utf8(b"a\xff"), std::str::from_utf8(b"a\xff").unwrap_err());
    gen(5); gen("s"); gen(2.5); gen('c');
    println!("{} {} {}", side(1), side(2), side(3));
    println!("{2} {0} {1}", side(1), side(2), side(3));
    let o: &dyn Display = &5; let q: &dyn Debug = &"dyn";
    println!("{o} {:>4} {q:?}", o);
    println!("{} {:?}", format_args!("{} {}", 1, "in"), format_args!("{:?}", "x"));
    let mut b = Buf { b: [0; 64], n: 0 };
    write!(b, "{}-{:03}", "ab", 7).unwrap(); writeln!(b).unwrap(); writeln!(b, "{b}", b = 1).unwrap();
    let r = write!(b, "{:80}", 1); println!("{} {:?}", b.n, r); b.n = 11;
    print!("{}", std::str::from_utf8(&b.b[..b.n]).unwrap());
    let r = { let w: &mut dyn Write = &mut b; w.write_fmt(format_args!("{}", 'x')) }; println!("{:?} {}", r, b.n);
    let null = std::ptr::null::<u8>(); println!("{:p} {:?} {:12p}|", null, null, null);
    let x = &5; println!("{}", *x as i32 + 1); let y = &mut 6; *y += 1; println!("{} {}", y, *y); *y = 1; println!("{y}");
    let _u: (&dyn Binary, &dyn Octal, &dyn UpperHex, &dyn LowerExp, &dyn UpperExp, &dyn Pointer) = (&1, &1, &1, &1, &1, &x);
    println!("{:b} {:o} {:X} {:e} {:E}", _u.0, _u.1, _u.2, _u.3, _u.4);
    println!(concat!("con", "cat {}"), stringify!(a + b));
    println!("{:?}", 'a'.to_uppercase()); println!("{} {}", 'ß'.to_uppercase(), "aB".chars().next().unwrap().escape_unicode());
    println!("multi
line \
        joined {}", 1);
    eprintln!("to stderr {}", 1); eprint!("x"); eprintln!();
    print!("end {}", 9);
}
