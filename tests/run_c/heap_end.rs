// Small blocks up to the last byte of the memory of a wasm program.
extern "C" { fn malloc(n: usize) -> *mut u8; fn putchar(c: i32) -> i32; }
fn main() {
    unsafe {
        let mut ok = true;
        for _ in 0..200000usize {
            let n = 12;
            let p = malloc(n);
            for k in 0..n { *p.add(k) = k as u8; }
            ok &= *p.add(n - 1) == (n - 1) as u8;
        }
        putchar(if ok { 111 } else { 110 }); putchar(10);
    }
}
