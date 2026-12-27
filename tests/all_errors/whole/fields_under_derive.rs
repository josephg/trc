// What a `derive` makes calls something for each field, or checks all fields in one place.
struct Plain;
#[derive(Clone, Copy, Debug, PartialEq, Default)]
struct Both {
    first: Plain,
    second: Plain,
}
#[derive(PartialEq)]
enum Either {
    Left(Plain),
    Right(Vec<Plain>),
}
fn compared(list: Vec<Plain>, option: Option<Plain>, numbers: Vec<u8>) {
    let _ = list == list;
    let _ = option == option;
    let _ = numbers == vec!["a"];
}

fn main() {}
