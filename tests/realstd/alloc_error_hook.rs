// What std does when there is no memory: the hook, which may unwind.
#![feature(alloc_error_hook)]
use std::alloc::{handle_alloc_error, set_alloc_error_hook, take_alloc_error_hook, Layout};
fn main() {
    set_alloc_error_hook(|l| { println!("hook {} {}", l.size(), l.align()); std::panic::resume_unwind(Box::new(l.size())); });
    let r = std::panic::catch_unwind(|| handle_alloc_error(Layout::new::<[u16; 21]>()));
    println!("{:?}", r.map(|_: ()| ()).unwrap_err().downcast_ref::<usize>());
    let _ = take_alloc_error_hook();
}
