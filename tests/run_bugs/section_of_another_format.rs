// The name that a section with code before `main` has in Mach-O means nothing in ELF, and the other way round.
#[cfg_attr(target_os = "macos", link_section = "__TEXT,init_array")]
#[cfg_attr(not(target_os = "macos"), link_section = "__DATA,__mod_init_func")]
#[inline(never)]
extern "C" fn answer() -> i32 { 42 }

fn main() {
    println!("{}", answer());
}
