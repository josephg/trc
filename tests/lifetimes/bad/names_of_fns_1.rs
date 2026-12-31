fn ty<T>() {}
fn st<T: 'static>(_: T) {}
fn v<'a>(x: &'a u8) { st(ty::<&'a u8>); }
