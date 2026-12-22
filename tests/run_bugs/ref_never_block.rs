// The value of a block that never ends has an open type behind a reference.
fn g(_: &u8) {} fn h(_: &mut u8) {} fn t<T>(_: &T) {}
fn f1() { g(&{ return }); }
fn f2() { g(&if true { return } else { return }); }
fn f3() { g(&if true { return; } else { return; }); }
fn f4() { g(&match 1 { _ => return }); }
fn f5() { g(&({ return })); }
fn f6() { g(&unsafe { return }); }
fn f7() { g(&loop { break return }); }
fn f8() { g(&{ { return } }); }
fn f9() { g(&{ loop {} }); }
fn f10() { g(&{ panic!() }); }
fn f11() { let x: &u8 = &{ let y = 1; return }; }
fn f12() { h(&mut { return }); let x = &{ return }; let _y: &u8 = x; } fn f13() { t(&{ return }); t(&return); }
fn main() { f1(); f3(); f4(); f5(); f6(); f7(); f8(); f12(); f13(); }
