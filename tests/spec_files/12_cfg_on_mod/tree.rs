#[cfg(off)] mod gone;
#[cfg(on)] mod here;
#[cfg(on)] pub fn n() -> i64 { here::n() + 1 }
#[cfg(not(on))] pub fn n() -> i64 { gone::n() }
