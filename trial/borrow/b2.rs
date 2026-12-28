const C: Cell<i32> = Cell::new(1);
fn one() { C.set(5); println!("{}", C.get()); }
fn two() { (&C).set(5); println!("{}", C.get()); }
fn main() { one(); two(); }
