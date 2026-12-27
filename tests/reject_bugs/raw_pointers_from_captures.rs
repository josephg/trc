// What a closure captures to hand it on as a raw pointer is a reference, and that is not always `Send` or lent often.
use std::cell::Cell;
fn send<T: Send>(_: T) {}
fn shared<F: Fn()>(_: F) {}
fn read(_: *const u8) {}
fn write(_: *mut u8) {}
fn cell(_: *const Cell<u8>) {}
fn a(s: &'static Cell<u8>) { send(move || cell(s)); } //~ ERROR
fn b(s: *const u8) { send(move || read(s)); } //~ ERROR
fn c(s: &mut u8) { shared(|| write(s)); } //~ ERROR
fn d(s: &'static u8) { send(async move { let p: *const u8 = s; std::future::ready(()).await; read(p); }); } //~ ERROR
fn main() {}
