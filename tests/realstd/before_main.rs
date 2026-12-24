// Fns that the loader calls before `main`: they are in statics in a section for that.
#![allow(dead_code)]
use std::sync::Mutex;
static LOG: Mutex<Vec<String>> = Mutex::new(Vec::new());
fn log(x: &str) { LOG.lock().unwrap().push(x.to_string()); }
extern "C" fn one() { log("one"); }
extern "C" fn two() { log("two"); }
unsafe extern "C" fn plain() { log("plain"); }
extern "C" fn with(argc: i32, argv: *const *const u8) { log(&format!("with {argc} {}", argv.is_null())); }

#[used]
#[cfg_attr(target_os = "macos", link_section = "__DATA,__mod_init_func")]
#[cfg_attr(any(target_os = "linux", target_os = "freebsd"), link_section = ".init_array")]
static A: [extern "C" fn(); 2] = [one, two];
#[used]
#[cfg_attr(target_os = "macos", link_section = "__DATA,__mod_init_func,mod_init_funcs")]
#[cfg_attr(any(target_os = "linux", target_os = "freebsd"), link_section = ".init_array")]
static B: unsafe extern "C" fn() = plain;
#[used]
#[cfg_attr(target_os = "macos", link_section = "__DATA,__mod_init_func")]
#[cfg_attr(any(target_os = "linux", target_os = "freebsd"), link_section = ".init_array")]
static C: extern "C" fn(i32, *const *const u8) = with;
macro_rules! submit { ($x:expr) => { const _: () = {
    #[used]
    #[cfg_attr(target_os = "macos", link_section = "__DATA,__mod_init_func")]
    #[cfg_attr(any(target_os = "linux", target_os = "freebsd"), link_section = ".init_array")]
    static F: extern "C" fn() = { extern "C" fn f() { log($x) } f };
}; } }
submit!("made by a macro");
// Nobody calls this, but the static in it is one of the program's.
fn unused() { submit!("in a fn"); }
struct Late;
impl Drop for Late { fn drop(&mut self) { println!("the end"); } }

fn main() {
    let _late = Late;
    // Which comes first is up to the linker.
    let mut l = LOG.lock().unwrap().clone();
    l.sort();
    println!("{l:?}");
}
