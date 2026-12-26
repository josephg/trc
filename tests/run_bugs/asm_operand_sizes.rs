// Operands of each size go into their registers, also those whose type is found only later. Only as much is loaded as is
// there, see `narrow` in asmx.rs.
use std::arch::asm;

#[cfg(target_arch = "aarch64")]
macro_rules! sum {
    ($a:expr, $b:expr, $width:literal) => {{
        let mut out: u64;
        unsafe {
            asm!(
                concat!("add {2:", $width, "}, {0:", $width, "}, {1:", $width, "}"),
                in(reg) $a, in(reg) $b, lateout(reg) out,
            )
        }
        out
    }};
}
#[cfg(target_arch = "aarch64")]
macro_rules! floats {
    ($a:expr, $b:expr, $class:literal) => {{
        let mut a = $a;
        unsafe {
            asm!(
                concat!("fadd {0:", $class, "}, {0:", $class, "}, {1:", $class, "}"),
                inout(vreg) a, in(vreg) $b,
            )
        }
        a
    }};
}
#[cfg(target_arch = "x86_64")]
macro_rules! sum {
    ($a:expr, $b:expr, "w") => {
        sum!($a, $b, "{0:e}, {1:e}", "{2:e}, {0:e}")
    };
    ($a:expr, $b:expr, "x") => {
        sum!($a, $b, "{0}, {1}", "{2}, {0}")
    };
    ($a:expr, $b:expr, $add:literal, $mov:literal) => {{
        let mut out: u64;
        unsafe { asm!(concat!("add ", $add), concat!("mov ", $mov), inout(reg) $a => _, in(reg) $b, lateout(reg) out) }
        out
    }};
}
#[cfg(target_arch = "x86_64")]
macro_rules! floats {
    ($a:expr, $b:expr, $class:literal) => {{
        let mut a = $a;
        unsafe { asm!(concat!("adds", $class, " {0}, {1}"), inout(xmm_reg) a, in(xmm_reg) $b) }
        a
    }};
}
#[cfg(target_arch = "aarch64")]
fn low_byte(x: u8) -> u8 {
    let mut out: u8;
    unsafe { asm!("and {0:w}, {1:w}, 255", out(reg) out, in(reg) x) }
    out
}
#[cfg(target_arch = "x86_64")]
fn low_byte(x: u8) -> u8 {
    let mut out: u8;
    unsafe { asm!("mov {0}, {1}", out(reg_byte) out, in(reg_byte) x) }
    out
}

#[cfg(target_arch = "x86_64")]
const SINGLE_DOUBLE: (f32, f64) = (1.5, 2.25);
fn main() {
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    {
        println!("{} {}", low_byte(200), sum!(60_000u16, 5u16, "w") as u16);
        println!("{} {}", sum!(4_000_000_000u32, 7u32, "w") as u32, sum!(u64::MAX - 9, 5u64, "x"));
        // The type of the first is known only behind the `asm!`.
        let later = 77;
        println!("{}", sum!(later, 1, "w") as u32);
        let _: i32 = later;
        let text = "abc";
        println!("{}", sum!(text.as_ptr(), 1usize, "x") - text.as_ptr() as u64);
        #[cfg(target_arch = "aarch64")]
        println!("{} {}", floats!(1.5f32, 2.0f32, "s"), floats!(2.25f64, 0.5f64, "d"));
        #[cfg(target_arch = "x86_64")]
        println!("{} {}", floats!(SINGLE_DOUBLE.0, 2.0f32, "s"), floats!(SINGLE_DOUBLE.1, 0.5f64, "d"));
    }
}
