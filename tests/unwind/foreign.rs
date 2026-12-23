// flags: -C panic=unwind
// An exception that is not ours passes our frames, but no `catch_unwind`.
#[repr(C, align(16))] struct E { class: u64, cleanup: Option<extern "C" fn(i32, *mut E)>, private: [u64; 4] }
extern "C" fn gone(why: i32, _: *mut E) { println!("deleted {why}"); }
extern "C-unwind" { fn _Unwind_RaiseException(e: *mut E) -> i32; }
#[inline(never)] fn raise(n: i32) -> i32 { if n == 0 { unsafe { _Unwind_RaiseException(Box::into_raw(Box::new(E { class: 0x1234, cleanup: Some(gone), private: [0; 4] }))) } } else { raise(n - 1) + 1 } }
fn main() { println!("{:?}", std::panic::catch_unwind(|| raise(3)).is_err()); }
