// What a foreign fn is declared to give is looked at where it is called.
extern "C" {
    fn give(c: i32) -> str;
    fn list(c: i32, ...) -> [u8];
    fn never_called() -> str;
}
fn main() {
    unsafe {
        give(1); //~ ERROR
    }
    unsafe {
        list(1, 2); //~ ERROR
    }
}
