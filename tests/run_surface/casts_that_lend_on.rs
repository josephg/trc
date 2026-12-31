// A `&mut` behind a reference is not moved by a cast to a pointer, also where the type of the number is still open.
struct Entry<K>(K);
impl<K> Entry<K> {
    fn key(&self) -> &K {
        &self.0
    }
}
fn same<K>(k: &K) -> &K {
    k
}
fn main() {
    let e = Entry(&mut 1);
    let known = Entry(&mut 2i32);
    let first = *e.key() as *const i32;
    let second = *known.key() as *const _;
    let k = &mut 3;
    let third = *same(&k) as *const i32;
    let r = &k;
    let fourth = *r as *const i32;
    assert_eq!(first, &raw const *e.0);
    assert_eq!(third, fourth);
    let of_int: *const i32 = second;
    assert_eq!(unsafe { (*first, *of_int, *third) }, (1, 2, 3));
}
