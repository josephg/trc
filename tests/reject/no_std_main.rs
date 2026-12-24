// flags: -C panic=abort
// `fn main` is called by std, which nothing brings in here.
#![no_std]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

fn main() {}
