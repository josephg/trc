// What clones of tuples, arrays, closures and fn pointers mention where no branch leads: all of it is fine, as the
// constant has a value for u64 (boa_engine). See also reject_bugs/constant_of_a_clone.rs.
struct Big<T>(T);
impl<T> Big<T> {
    const OK: () = assert!(size_of::<T>() > 4);
}
impl<T: Copy> Clone for Big<T> {
    fn clone(&self) -> Self {
        let () = Self::OK;
        Big(self.0)
    }
}
fn again<C: Clone>(c: &C) -> C {
    c.clone()
}
fn main() {
    if false {
        let name = String::new();
        again(&(Big(1u64), name.clone()));
        again(&[vec![1u8]]);
        again(&[(1u8, 2)]);
        again(&(1u8, &0));
        again(&(main as fn()));
        again(&main);
        let len = move || name.len();
        again(&len)();
        let f: fn(&(u8, String)) -> (u8, String) = Clone::clone;
        f(&(1, String::new()));
        println!("{:p}", main as fn());
    }
    println!("{}", again(&(Big(3u64), 4)).1);
}
