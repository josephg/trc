// What std does when there is no memory: the hook. Where panics unwind it may do that, too; elsewhere one that ends the program.
#![feature(alloc_error_hook)]
use std::alloc::{handle_alloc_error, set_alloc_error_hook, take_alloc_error_hook, Layout};
fn no_room() { handle_alloc_error(Layout::new::<[u16; 21]>()) }
fn main() {
    if cfg!(panic = "unwind") {
        set_alloc_error_hook(|l| std::panic::resume_unwind(Box::new(l.size())));
        assert_eq!(std::panic::catch_unwind(no_room).unwrap_err().downcast_ref::<usize>(), Some(&42));
        let _ = take_alloc_error_hook();
    }
    set_alloc_error_hook(|l| { println!("hook {} {}", l.size(), l.align()); std::process::exit(0) });
    no_room();
}
