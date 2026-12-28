use lab::*; fn main() { let mut a = Vec::new(); let mut b = Vec::new(); if false { a = b; b = Vec::new() } b.push(true); show!(a.len(), b); }
