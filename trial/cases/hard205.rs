use lab::*; fn u() {} fn main() { let a = u(); let b = (); show!(a == b); let c = { 1; }; show!(c); }
