// One list is open, and `>>=` would end two.
type Many<T>>=Vec<T>; //~ ERROR expected

fn main() {}
