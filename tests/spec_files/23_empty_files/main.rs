// Empty files, files of blanks, of comments only, of attributes only.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
mod empty;
mod blank;
mod comment;
mod comment_open_end;
mod doc;
mod attributes;
mod one_line_feed;
mod after;
fn main() { p(after::n()); }
