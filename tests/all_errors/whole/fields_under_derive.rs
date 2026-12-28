// What a `derive` makes calls something for each field, or checks all fields in one place.
struct Plain;
#[derive(Clone, Debug, PartialEq, Default)]
struct Both {
    first: Plain,
    second: Plain,
}
#[derive(PartialEq)]
enum Either {
    Left(Plain),
    Right(Vec<Plain>),
}
fn compared(list: Vec<Plain>, option: Option<Plain>) {
    let _ = list == list;
    let _ = option == option;
}

fn main() {}
