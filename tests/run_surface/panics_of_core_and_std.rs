// edition: 2018
// `panic!` of std takes any value, that of core only what a text can be made of: which one it is hangs on the path.
#![allow(warnings)]
use std::panic::catch_unwind;
fn text(of: impl FnOnce() + std::panic::UnwindSafe) -> String {
    let e = catch_unwind(of).unwrap_err();
    match e.downcast_ref::<String>() {
        Some(s) => format!("String {s}"),
        None => match e.downcast_ref::<&str>() {
            Some(s) => format!("str {s}"),
            None => format!("other {:?}", e.downcast_ref::<u8>()),
        },
    }
}
mod by_glob {
    use ::core::prelude::v1::*;
    pub fn f() {
        panic!(&std::string::String::from("glob"));
    }
}
fn main() {
    std::panic::set_hook(Box::new(|_| ()));
    assert_eq!(text(|| panic!(7u8)), "other Some(7)");
    assert_eq!(text(|| panic!(String::from("a"))), "String a");
    assert_eq!(text(|| std::panic!(8u8)), "other Some(8)");
    assert_eq!(text(|| assert!(false, 9u8)), "other Some(9)");
    assert_eq!(text(|| core::panic!(&String::from("b"))), "String b");
    assert_eq!(text(by_glob::f), "String glob");
    let n = std::hint::black_box(1);
    assert_eq!(text(move || panic!("c {}", n)), "String c 1");
    assert_eq!(text(|| panic!()), "str explicit panic");
}
