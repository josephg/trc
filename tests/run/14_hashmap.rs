// Open-addressing hash map + PRNG + sieve: a realistic mid-size program.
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
const CAP: usize = 256;

#[derive(Clone, Copy)]
enum Slot {
    Free,
    Dead,
    Used { key: u32, val: i64 },
}

#[derive(Clone, Copy)]
enum Lookup {
    Found(i64),
    Missing,
}

struct Map {
    slots: [Slot; CAP],
    len: usize,
}

struct Rng {
    state: u64,
}

impl Rng {
    fn next(&mut self) -> u32 {
        self.state ^= self.state << 13;
        self.state ^= self.state >> 7;
        self.state ^= self.state << 17;
        (self.state >> 16) as u32
    }
    fn below(&mut self, n: u32) -> u32 {
        self.next() % n
    }
}

fn hash(k: u32) -> usize {
    (k.wrapping_mul(0x9E37_79B1) >> 24) as usize
}

impl Map {
    fn new() -> Map {
        Map { slots: [Slot::Free; CAP], len: 0 }
    }
    // Index of `key`'s slot, or of the first reusable slot.
    fn probe(&self, key: u32) -> (usize, bool) {
        let mut i = hash(key) % CAP;
        let mut reuse = CAP;
        loop {
            match &self.slots[i] {
                Slot::Used { key: k, .. } if *k == key => return (i, true),
                Slot::Used { .. } => {}
                Slot::Dead => {
                    if reuse == CAP {
                        reuse = i;
                    }
                }
                Slot::Free => return (if reuse == CAP { i } else { reuse }, false),
            }
            i = (i + 1) % CAP;
        }
    }
    fn add(&mut self, key: u32, delta: i64) {
        let (i, found) = self.probe(key);
        if found {
            if let Slot::Used { val, .. } = &mut self.slots[i] {
                *val += delta;
            }
        } else {
            self.slots[i] = Slot::Used { key, val: delta };
            self.len += 1;
        }
    }
    fn get(&self, key: u32) -> Lookup {
        match self.probe(key) {
            (i, true) => match self.slots[i] {
                Slot::Used { val, .. } => Lookup::Found(val),
                _ => Lookup::Missing,
            },
            (_, false) => Lookup::Missing,
        }
    }
    fn remove(&mut self, key: u32) -> bool {
        let (i, found) = self.probe(key);
        if found {
            self.slots[i] = Slot::Dead;
            self.len -= 1;
        }
        found
    }
}

fn sieve() -> usize {
    let mut composite = [false; 2000];
    let mut count = 0;
    for i in 2..composite.len() {
        if composite[i] {
            continue;
        }
        count += 1;
        let mut j = i * i;
        while j < composite.len() {
            composite[j] = true;
            j += i;
        }
    }
    count
}

fn main() {
    let mut rng = Rng { state: 0x1234_5678_9abc_def1 };
    let mut m = Map::new();
    for i in 0..5000 {
        let k = rng.below(150);
        if rng.below(4) == 0 {
            m.remove(k);
        } else {
            m.add(k, i % 17);
        }
    }
    p(m.len as i64);
    let mut total = 0;
    let mut missing = 0;
    for k in 0..150 {
        match m.get(k) {
            Lookup::Found(v) => total += v * (k as i64 + 1),
            Lookup::Missing => missing += 1,
        }
    }
    p(total);
    p(missing);
    p(sieve() as i64);
    nl();
}
