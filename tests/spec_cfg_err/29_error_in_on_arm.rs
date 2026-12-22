// E0308: a mistake in an arm that is on
fn main() {
    let _x: i32 = match 1 {
        #[cfg(off)] 1 => true,
        #[cfg(not(off))] 2 => true, //~
        _ => 1,
    };
}
