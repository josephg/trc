//! Writes what an image needs of the source: the tokens of all files, dense, with symbols numbered by first use (so that nothing depends on
//! the schedule), and the text of the symbols. OUT.tok, OUT.sym, and OUT.files with path and number of tokens.
use crate::{lex::*, load};
use std::path::PathBuf;
pub fn main(a: &[String]) {
    let roots: Vec<PathBuf> = a[1..].iter().take_while(|x| !x.starts_with('-')).map(PathBuf::from).collect();
    let c = match load::load(&roots, 4, &load::cfgs(a), 0) { Ok(c) => c, Err(e) => { for x in &e { println!("{x}"); } std::process::exit(1) } };
    let mut num = vec![0u32; c.syms.count() + 1];
    for (i, n) in num.iter_mut().enumerate().take(s::NPRE as usize) { *n = i as u32 + 1; }
    let (mut n, mut text) = (s::NPRE, String::new());
    let (mut out, mut files): (Vec<u8>, String) = (vec![], String::new());
    for f in &c.files {
        files.push_str(&format!("{} {}\n", f.path.display(), f.tok.1));
        for i in f.tok.0..f.tok.0 + f.tok.1 {
            let mut t = unsafe { *c.toks.add(i as usize) };
            let kd = t & 63;
            if matches!(kd, k::IDENT | k::KW | k::MACID | k::STR | k::BSTR | k::LIFE | k::INTBIG | k::FLOAT | k::CSTR) {
                let y = (t >> 6) as usize;
                if num[y] == 0 {
                    n += 1; num[y] = n;
                    let o = c.syms.names.raw_get(y as u32) as usize;
                    let b = unsafe { std::slice::from_raw_parts(c.src.add(o), 1 << 16) };
                    let l = if matches!(kd, k::STR | k::BSTR | k::CSTR) { let q = b.iter().position(|x| *x == b'"').unwrap(); let mut e = q + 1; while b[e] != b'"' { e += 1 + (b[e] == b'\\') as usize; } e + 1 }
                        else { b.iter().position(|x| !x.is_ascii_alphanumeric() && *x != b'_' && *x != b'\'').unwrap() };
                    text.push_str(&String::from_utf8_lossy(&b[..l])); text.push('\0');
                }
                t = kd | (num[y] - 1) << 6;
            }
            out.extend(t.to_le_bytes());
        }
        out.extend(k::EOF.to_le_bytes());
    }
    println!("{} files {} tokens {} symbols; tokens {:.2} MB text {:.2} MB", c.files.len(), out.len() / 4, n, out.len() as f64 / 1e6, text.len() as f64 / 1e6);
    std::fs::write(format!("{}.tok", a[0]), out).unwrap(); std::fs::write(format!("{}.sym", a[0]), text).unwrap(); std::fs::write(format!("{}.files", a[0]), files).unwrap();
}
