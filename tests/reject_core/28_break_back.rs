fn main() { let x = loop { if true { break &mut 1; } break &2; }; }
