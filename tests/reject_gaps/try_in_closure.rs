// What a `?` gives back is no value of the closure or block around it.
fn closure() {
    let _ = || {
        let x: u8 = Some(1u8)?; //~ ERROR
        x
    };
}
fn block() {
    let _ = async {
        let x: u8 = Some(1u8)?; //~ ERROR
        x
    };
}
fn main() {}
