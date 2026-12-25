// cannot borrow `*m` as mutable more than once at a time
// Problem case 3 of NLL: the first borrow is only returned where the map is not used any more.
use std::collections::HashMap;
fn get_or_insert(m: &mut HashMap<i32, i32>) -> &mut i32 {
    if let Some(x) = m.get_mut(&1) {
        return x;
    }
    m.insert(1, 2);
    m.get_mut(&1).unwrap()
}
fn main() {
    let mut m = HashMap::new();
    *get_or_insert(&mut m) += 1;
    *get_or_insert(&mut m) += 1;
    assert_eq!(m[&1], 4);
}
