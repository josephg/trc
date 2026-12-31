fn f<'a>(x: fn(&'a u8) -> &u8) -> fn(&'a u8) -> &'static u8 { x }
