// A macro in a body that makes the type of a fn pointer, which begins like an item.
macro_rules! abi { (($($p:tt)*),($($s:tt)*)) => { $($p)* extern "C" $($s)* }; }
macro_rules! efi {
    (@munch(($($p:tt)*),(pub $($s:tt)*))) => { efi!{@munch(($($p)* pub),($($s)*))} };
    (@munch(($($p:tt)*),(unsafe $($s:tt)*))) => { efi!{@munch(($($p)* unsafe),($($s)*))} };
    (@munch(($($p:tt)*),($($s:tt)*))) => { abi!{($($p)*),($($s)*)} };
    ($($a:tt)*) => { efi!{@munch((),($($a)*))} };
}
type T = efi! {fn(i32) -> i32};
efi! {pub unsafe fn u(a: u8) -> u8 { a + 1 }}
fn main() {
    let _: efi! {fn()} = { efi! {fn k() {}} k };
    let g: efi! {fn(i32) -> i32} = { efi! {fn eficall(a: i32) -> i32 { a * 2 }} eficall };
    let u: efi! {unsafe fn(u8) -> u8} = u;
    let t: T = g; println!("{} {}", t(4), unsafe { u(1) });
}
