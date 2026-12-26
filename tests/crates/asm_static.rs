//@ probes.rs:
// Statics that assembly defines, see run_linux/asm_static.rs, in a crate that others use: in a fn, in one that the
// program compiles, and by a macro.
#[cfg(not(target_family = "wasm"))]
#[macro_export]
macro_rules! probe {
    ($name:ident, $text:literal) => {{
        extern "C" {
            static $name: u16;
        }
        #[allow(named_asm_labels)]
        unsafe {
            std::arch::asm!($text);
            (&raw const $name).read_volatile()
        }
    }};
}
// Wasm has no `asm!`: only the numbers are the same there.
#[cfg(target_family = "wasm")]
#[macro_export]
macro_rules! probe {
    ($name:ident, $text:literal) => {
        $text.as_bytes()[$text.len() - 13] as u16 - 48
    };
}
pub fn plain() -> u16 {
    probe!(of_plain, ".pushsection .probes, \"aw\"\nof_plain: .short 5\n.popsection")
}
#[inline]
pub fn inlined() -> u16 {
    probe!(of_inlined, ".pushsection .probes, \"aw\"\nof_inlined: .short 6\n.popsection")
}
pub fn generic<T>(x: T) -> (T, u16) {
    (x, probe!(of_generic, ".pushsection .probes, \"aw\"\nof_generic: .short 7\n.popsection"))
}
//@ main.rs: probes
fn main() {
    println!("{} {} {:?}", probes::plain(), probes::inlined(), probes::generic("x"));
    println!("{}", probes::probe!(of_main, ".pushsection .probes, \"aw\"\nof_main: .short 8\n.popsection"));
}
//@ expected
5 6 ("x", 7)
8
