// A method of the same name that the type has itself, or another trait, does not use the import of a trait.
#![deny(unused_imports)]
#![allow(dead_code)]

mod idle {
    use std::io::{BufRead, Read}; //~ ERROR unused import: `BufRead`

    pub fn read(mut f: std::fs::File) -> String {
        let mut s = String::new();
        f.read_to_string(&mut s).unwrap();
        for _ in s.lines() {}
        s
    }
}

mod used {
    use std::fmt::Write;
    use std::io::BufRead;

    pub fn count(r: impl std::io::Read) -> usize {
        let mut s = String::new();
        s.write_str("a").unwrap();
        std::io::BufReader::new(r).lines().count() + s.lines().count()
    }
}

fn main() {}
