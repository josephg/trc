// Blocks to which `asm!` jumps.
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
mod test {
    use std::arch::asm;

    struct Told<'a>(&'a mut Vec<u8>, u8);
    impl Drop for Told<'_> { fn drop(&mut self) { self.0.push(self.1); } }

    #[cfg(target_arch = "x86_64")]
    macro_rules! jump { ($($t:tt)*) => { asm!("jmp {}", $($t)*) } }
    #[cfg(target_arch = "aarch64")]
    macro_rules! jump { ($($t:tt)*) => { asm!("b {}", $($t)*) } }

    fn past() -> u32 { let mut n = 1; unsafe { asm!("/* {} */", label { n = 2; }) } n }
    fn taken() -> u32 { let n; unsafe { jump!(label { n = 5; }, options(noreturn)); } n }
    fn away(l: &mut Vec<u8>) -> u32 {
        let _a = Told(l, 1);
        unsafe { jump!(label { return 7; }); }
        8
    }
    fn out_of_loop() -> u32 { let mut n = 0; loop { n += 1; if n < 4 { continue; } unsafe { jump!(label { break; }); } } n }
    fn never() -> u32 { unsafe { jump!(label { let s = String::from("gone"); return s.len() as u32; }, options(noreturn, nomem, nostack)) } }

    /// 0: neither, 1: less, 2: the same.
    fn which(a: u64, b: u64, l: &mut Vec<u8>) -> u32 {
        let s = String::from("moved");
        let mut n = 0;
        unsafe {
            #[cfg(target_arch = "x86_64")]
            asm!("cmp {a}, {b}", "jb {less}", "je {same}", a = in(reg) a, b = in(reg) b, less = label { let _t = Told(l, 1); n += 1; }, same = label { drop(s); l.push(2); n += 2; }, options(nomem, nostack));
            #[cfg(target_arch = "aarch64")]
            asm!("cmp {a}, {b}", "b.lo {less}", "b.eq {same}", a = in(reg) a, b = in(reg) b, less = label { let _t = Told(l, 1); n += 1; }, same = label { drop(s); l.push(2); n += 2; }, options(nomem, nostack));
        }
        n
    }
    pub fn all() {
        let mut l = vec![];
        assert_eq!((past(), taken(), away(&mut l), out_of_loop(), never()), (1, 5, 7, 4, 4));
        assert_eq!((which(3, 2, &mut l), which(1, 2, &mut l), which(2, 2, &mut l)), (0, 1, 2));
        assert_eq!(l, [1, 1, 2]);
        let c = |x: u64| { let mut y = x; unsafe { jump!(label { y *= 2; }); } y };
        assert_eq!(c(21), 42);
    }
}
#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
mod test { pub fn all() {} }

fn main() { test::all(); println!("ok"); }
