// The place of the error is the end of the file, which ends with a newline.
fn main() {
    if true {
        drop(1);
    }
