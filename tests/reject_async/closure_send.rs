fn send<T: Send>(_: T) {} async fn w() {}
fn main() { let p = 0 as *const u8; let c = async move || { w().await; let _x = &p; }; send(c()); }
