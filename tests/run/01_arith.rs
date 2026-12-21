// Integer types, literals, arithmetic, shifts, bit ops, casts.
extern "C" {
    fn putchar(c: i32) -> i32;
}

fn put(c: u8) {
    unsafe {
        putchar(c as i32);
    }
}
fn print_u64(n: u64) {
    if n >= 10 {
        print_u64(n / 10);
    }
    put(b'0' + (n % 10) as u8);
}
fn print_i64(n: i64) {
    if n < 0 {
        put(b'-');
        print_u64((n as u64).wrapping_neg());
    } else {
        print_u64(n as u64);
    }
}
// Prints `n` and a separating space.
fn p(n: i64) {
    print_i64(n);
    put(b' ');
}
fn nl() {
    put(b'\n');
}
fn id_i64(x: i64) -> i64 {
    x
}

fn widths() {
    let a: i8 = -128;
    let b: i16 = -32768;
    let c: i32 = -2147483648;
    let d: i64 = -9223372036854775808;
    p(a as i64);
    p(b as i64);
    p(c as i64);
    p(d);
    nl();
    let e: u8 = 255;
    let f: u16 = 0xffff;
    let g: u32 = 0xffff_ffff;
    let h: u64 = 0xffff_ffff_ffff_ffff;
    p(e as i64);
    p(f as i64);
    p(g as i64);
    print_u64(h);
    nl();
    p(i8::MAX as i64);
    p(i32::MIN as i64);
    p(i64::MAX);
    print_u64(usize::MAX as u64);
    nl();
}

fn casts() {
    let x = id_i64(-1);
    p(x as u8 as i64);
    p(x as u16 as i64);
    p(x as u32 as i64);
    p(x as i8 as i64);
    print_u64(x as u64);
    nl();
    let y = id_i64(0x1_2345_6789);
    p(y as i32 as i64);
    p(y as u8 as i8 as i64);
    p(y as u8 as i32 as i64);
    p((200u8 as i8) as i64);
    p(200u8 as i64);
    p(true as i64 + false as i64);
    p('A' as u32 as i64);
    p((66u8 as char) as i64);
    p('\u{1F600}' as i64);
    nl();
}

fn div_rem(a: i64, b: i64) {
    p(a / b);
    p(a % b);
}

fn shifts(n: u32) {
    let a: i32 = -256;
    let b: u32 = 0xF000_0000;
    let c: u8 = 0b1000_0001;
    p((a >> n) as i64);
    p((b >> n) as i64);
    p((c << n) as i64); // bits shifted out are lost, not a panic
    p((c >> n) as i64);
    p((1u64 << (n + 30)) as i64);
    p((1i16 << 15u8) as i64);
    nl();
}

fn bits(a: u32, b: u32) {
    p((a & b) as i64);
    p((a | b) as i64);
    p((a ^ b) as i64);
    p(!a as i64);
    p(!(a as i32) as i64);
    p(!0u8 as i64);
    p((a & 0xF0 == 0) as i64 + 0o17 + 0b11); // `==` binds looser than `&` in Rust
    nl();
}

fn wrapping() {
    let m: u32 = 0xffff_fff0;
    p(m.wrapping_add(0x20) as i64);
    p(5u8.wrapping_sub(10) as i64);
    p(100i8.wrapping_add(100) as i64);
    p(2147483647i32.wrapping_mul(3) as i64);
    p(i32::MIN.wrapping_neg() as i64);
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < 8 {
        h = (h ^ i).wrapping_mul(0x100_0000_01b3);
        i += 1;
    }
    print_u64(h);
    nl();
}

fn assign_ops(start: i32) {
    let mut x = start;
    x += 10;
    x *= 3;
    x -= 4;
    x /= 5;
    p(x as i64);
    x %= 4;
    x <<= 6;
    x >>= 1;
    x |= 5;
    x &= 0x7d;
    x ^= 1;
    p(x as i64);
    nl();
}

fn compare(a: u64, b: u64, c: i64, d: i64) {
    // Signedness must select the right condition code.
    p((a < b) as i64);
    p((c < d) as i64);
    p((a >= b) as i64);
    p((c >= d) as i64);
    p((a == b) as i64);
    p((c != d) as i64);
    p((false < true) as i64);
    p(('a' <= 'b') as i64);
    nl();
}

fn main() {
    widths();
    casts();
    div_rem(17, 5);
    div_rem(-17, 5);
    div_rem(17, -5);
    div_rem(-17, -5);
    nl();
    shifts(4);
    bits(0xF0F0, 0x0FF0);
    wrapping();
    assign_ops(7);
    compare(1, 0xffff_ffff_ffff_ffff, 1, -1);
    p(2 + 3 * 4 - 10 / 3 % 2);
    p(-2 * -3);
    p(-id_i64(5) - -5);
    nl();
}
