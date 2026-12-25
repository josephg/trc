// flags: --edition 2021
#![deny(if_let_rescope)] struct D; impl Drop for D { fn drop(&mut self) {} } impl D { fn get(&self) -> Option<u8> { None } } fn main() { if let Some(_) = D.get() {} else {} }
