#![crate_type = "lib"]
#![no_std]
#[panic_handler] fn f(_: &u8) -> ! { loop {} }
