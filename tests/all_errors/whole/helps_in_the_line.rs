// Helps that rustc shows beside the place.
struct Holder { number: u8 }
fn methods(holder: Holder, some: Option<u8>, list: [u8; 2]) {
    holder.number(3);
    some.cloned();
    list.count();
}

fn main() {}
