// `\x01` in a name for the linker: it is used as it stands, without the `_` that macOS puts in front of names.
extern "C" {
    #[cfg_attr(target_vendor = "apple", link_name = "\x01_abs")]
    #[cfg_attr(not(target_vendor = "apple"), link_name = "\x01abs")]
    fn magnitude(x: i32) -> i32;
    #[link_name = "\x01_with_underscore"]
    fn declared(x: i32) -> i32;
}

#[cfg_attr(target_vendor = "apple", export_name = "with_underscore")]
#[cfg_attr(not(target_vendor = "apple"), export_name = "_with_underscore")]
pub extern "C" fn defined(x: i32) -> i32 {
    x + 1
}

fn main() {
    println!("{} {}", unsafe { magnitude(-4) }, unsafe { declared(3) });
}
