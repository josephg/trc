// A larger item macro in the style of `bitflags!`: a type, constants, methods, trait impls and a table of names, used
// twice, once within a macro.
extern "C" {
    fn putchar(c: i32) -> i32;
}
fn put(c: u8) {
    unsafe {
        putchar(c as i32);
    }
}
fn digits(n: u64) {
    if n >= 10 {
        digits(n / 10);
    }
    put(b'0' + (n % 10) as u8);
}
// Prints `n` and a space.
fn p(n: i64) {
    if n < 0 {
        put(b'-');
        digits((n as u64).wrapping_neg());
    } else {
        digits(n as u64);
    }
    put(b' ');
}
fn nl() {
    put(b'\n');
}
// Prints a text, a bar and a space.
fn s(t: &str) {
    let b = t.as_bytes();
    for i in 0..b.len() {
        put(b[i]);
    }
    put(b'|');
    put(b' ');
}

macro_rules! flags {
    (
        $(#[$outer:meta])*
        $vis:vis struct $Name:ident: $T:ty {
            $(
                $(#[$inner:meta])*
                const $Flag:ident = $value:expr;
            )*
        }
        $($t:tt)*
    ) => {
        $(#[$outer])*
        #[derive(Clone, Copy)]
        $vis struct $Name {
            bits: $T,
        }
        impl $Name {
            $(
                $(#[$inner])*
                #[allow(dead_code)]
                pub const $Flag: $Name = $Name { bits: $value };
            )*
            const NAMES: &'static [(&'static str, $T)] = &[$((stringify!($Flag), $value)),*];
            pub fn bits(&self) -> $T {
                self.bits
            }
            pub fn empty() -> $Name {
                $Name { bits: 0 }
            }
            pub fn all() -> $Name {
                $Name { bits: 0 $(| $Name::$Flag.bits)* }
            }
            pub fn contains(&self, o: $Name) -> bool {
                self.bits & o.bits == o.bits
            }
            pub fn insert(&mut self, o: $Name) {
                self.bits |= o.bits;
            }
            pub fn remove(&mut self, o: $Name) {
                self.bits &= !o.bits;
            }
        }
        impl $crate::Show for $Name {
            fn show(&self) {
                let mut rest = self.bits;
                for i in 0..$Name::NAMES.len() {
                    let (name, bits) = $Name::NAMES[i];
                    if bits != 0 && rest & bits == bits {
                        $crate::s(name);
                        rest &= !bits;
                    }
                }
                $crate::p(rest as i64);
            }
        }
        flags! { $($t)* }
    };
    () => {};
}
trait Show {
    fn show(&self);
}
macro_rules! union {
    ($n:ident: $($f:ident)|*) => {
        {
            let mut r = $n::empty();
            $(r.insert($n::$f);)*
            r
        }
    };
}
macro_rules! generate {
    ($($n:ident $f:ident $t:ty)*) => {
        flags! {
            $(
                struct $n: $t {
                    const $f = 1;
                    const NEXT = Self::$f.bits << 1;
                }
            )*
        }
    };
}
flags! {
    /// Access rights.
    pub struct Access: u32 {
        /// Reading.
        const READ = 1;
        const WRITE = 1 << 1;
        const EXEC = 1 << 2;
        const ALL = Self::READ.bits | Self::WRITE.bits | Self::EXEC.bits;
    }
    struct Small: u8 {
        const LOW = 0x01;
        const HIGH = 0x80;
    }
    struct None: u64 {}
}
generate!(Red R u8 Green G u16);
fn main() {
    let mut a = union!(Access: READ | EXEC);
    p(a.bits() as i64);
    a.show();
    a.insert(Access::WRITE);
    p(a.contains(Access::ALL) as i64);
    a.remove(union!(Access: READ | WRITE));
    p(a.contains(Access::READ) as i64);
    a.show();
    nl();
    Small::all().show();
    Small { bits: 0x83 }.show();
    p(Access::all().bits() as i64);
    None::all().show();
    p(None::NAMES.len() as i64);
    nl();
    Red::all().show();
    Green::NEXT.show();
    union!(Green:).show();
    nl();
}
