// Stores at offsets that look like flags of other instructions (16384 and 32768), and what follows them.
struct Far { a: [u32; 4096], b: usize, c: [u32; 4094], d: usize, e: u8 }
#[inline(never)]
fn make(x: usize) -> Far { Far { a: [x as u32; 4096], b: x + 1, c: [7; 4094], d: x + 2, e: x as u8 } }
fn main() {
    let mut total = 0;
    for i in 0..5usize {
        let mut f = Far { a: [0; 4096], b: 0, c: [0; 4094], d: 0, e: 0 };
        while f.b < 4 { f.a[f.b] = f.b as u32; f.b += 1; f.d += f.b; }
        let g = make(i);
        total += f.a[3] as usize + f.b + f.d + g.b + g.d + g.a[4095] as usize + g.c[4093] as usize + g.e as usize;
        f.b = 9; f.d = i; f.e = 3;
        total += std::hint::black_box(&f).b * std::hint::black_box(&f).d + f.e as usize;
    }
    println!("{total}");
}
