// flags: -C panic=unwind
// The same without a catch.
#[repr(C, align(16))] struct E { class: u64, cleanup: Option<extern "C" fn(i32, *mut E)>, private: [u64; 4] }
extern "C-unwind" { fn _Unwind_RaiseException(e: *mut E) -> i32; }
fn main() { let _ = std::panic::catch_unwind(|| 1); println!("raises"); unsafe { _Unwind_RaiseException(Box::into_raw(Box::new(E { class: 0x1234, cleanup: None, private: [0; 4] }))); } println!("not here"); }
