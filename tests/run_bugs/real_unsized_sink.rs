use std::fmt::{self, Write};
struct S; impl S { fn w<W: Write + ?Sized>(&self, s: &mut W) -> fmt::Result { s.write_str("S") } }
struct R<'a, W: ?Sized> { sink: &'a mut W, r: &'a S }
impl<'a, W> Write for R<'a, W> where W: Write + ?Sized { fn write_str(&mut self, s: &str) -> fmt::Result { for c in s.chars() { self.write_char(c)?; } Ok(()) }
 fn write_char(&mut self, c: char) -> fmt::Result { if c == 'x' { self.r.w(self.sink)?; } else { self.sink.write_char(c)?; } Ok(()) } }
struct D; impl fmt::Display for D { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { R { sink: f, r: &S }.write_str("axb") } }
fn main() { println!("{D}"); }
