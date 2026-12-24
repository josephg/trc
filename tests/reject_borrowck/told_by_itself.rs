trait Own {}
impl<'b> Own for &'b mut Vec<u8> {}
fn ev<B: Own>(_b: B) {}
fn main() { let mut v = vec![]; let buf: &mut Vec<u8> = &mut v; ev(buf);
 buf.clear(); //~ borrow of moved value: `*buf`
}
