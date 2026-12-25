// `let _: T;` asks for no room, so `T` need not have a size.
trait Bar {}
fn f<T: ?Sized>() { let _: T; let _: (u8, dyn Bar); }
fn main() { let _: str; let _: [u8]; let _: dyn Bar; let _: str = *"a"; let _: [u8] = b"a"[..]; f::<str>(); println!("ok"); }
