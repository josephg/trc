//@ a.rs
#[no_mangle] pub static A_TAB: [i64; 3] = [7, 8, 9];
#[export_name = "the count"] pub static mut COUNT: i64 = 1;
extern "C" { static mut IN_MAIN: i64; #[link_name = "deep"] pub static DEEP: &'static i64; static NOT_USED_ANYWHERE: u8; }
pub fn bump<T>(_: T) -> i64 { unsafe { COUNT += 1; IN_MAIN += 10; IN_MAIN + *DEEP } }
pub static AT: &[i64; 3] = &A_TAB;
//@ b.rs: a
extern "C" { static A_TAB: [i64; 3]; #[link_name = "the count"] static mut C: i64; }
pub fn look() -> i64 { unsafe { A_TAB[2] * 100 + C } }
#[no_mangle] static deep: &i64 = &a::AT[1];
//@ main.rs: a b io
#[no_mangle] static mut IN_MAIN: i64 = 5;
extern "C" { static A_TAB: [i64; 3]; } const K: &[i64; 3] = unsafe { &A_TAB }; static S: (i64, &i64) = unsafe { (4, &A_TAB[1]) };
fn main() {
    io::n(a::bump(1u8)); io::n(a::bump("")); io::n(b::look()); unsafe { io::n(IN_MAIN); io::n(*a::DEEP); io::n(a::COUNT); io::n(A_TAB[1]); }
    io::n(K[2] + S.0 + *S.1); io::n((K as *const [i64; 3] as usize == a::AT as *const [i64; 3] as usize) as i64);
}
//@ expected
23
33
903
25
8
3
8
21
1
