extern "C" { fn putchar(c: i32) -> i32; }
mod a;
fn p(s: &str) { let b = s.as_bytes(); let mut i = 0; while i < b.len() { unsafe { putchar(b[i] as i32); } i += 1; } }
fn main() {
    p("one \
       line
two\

	  end
"); p(a::S);
}
