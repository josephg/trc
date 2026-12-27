//! Ways to share stored bodies between threads: filled once by whoever needs one first, read very often, dropped between builds.
//! Prints ns for each operation, the least of 7 rounds, by threads.
use std::{
    collections::HashMap,
    hint::black_box,
    sync::{
        atomic::{AtomicPtr, AtomicU32, AtomicUsize, Ordering::*},
        Arc, Mutex, OnceLock, RwLock,
    },
    time::Instant,
};
/// Like a stored body: some 300 bytes of heads, of which a reader looks at two lines of the cache.
struct Body([u64; 40]);
fn body(i: usize) -> Body {
    Body([i as u64; 40])
}
fn look(b: &Body) -> u64 {
    b.0[3] ^ b.0[20]
}
const N: usize = 100_000;
const PAGE: usize = 1024;
type Pages<T> = Box<[OnceLock<Box<[T]>>]>;
fn pages<T>() -> Pages<T> {
    (0..N.div_ceil(PAGE)).map(|_| OnceLock::new()).collect()
}
fn at<T: Default>(p: &Pages<T>, i: usize) -> &T {
    &p[i / PAGE].get_or_init(|| (0..PAGE).map(|_| T::default()).collect())[i % PAGE]
}

/// What each way has to do: find body `i`, or make it.
trait Way: Sync {
    const SLOW: bool = false;
    fn new() -> Self;
    fn read(&self, i: usize) -> u64;
    fn batch(&self, l: &[usize]) -> u64 {
        l.iter().map(|i| self.read(*i)).sum()
    }
}
/// Today: a table of raw pointers.
struct Raw(Box<[AtomicPtr<Body>]>);
impl Way for Raw {
    fn new() -> Self {
        Raw((0..N).map(|_| AtomicPtr::default()).collect())
    }
    fn read(&self, i: usize) -> u64 {
        let p = self.0[i].load(Acquire);
        if !p.is_null() {
            return look(unsafe { &*p });
        }
        let new = Box::into_raw(Box::new(body(i)));
        match self.0[i].compare_exchange(std::ptr::null_mut(), new, AcqRel, Acquire) {
            Ok(_) => look(unsafe { &*new }),
            Err(p) => {
                drop(unsafe { Box::from_raw(new) });
                look(unsafe { &*p })
            }
        }
    }
}
impl Drop for Raw {
    fn drop(&mut self) {
        for p in &mut self.0 {
            let p = *p.get_mut();
            if !p.is_null() {
                drop(unsafe { Box::from_raw(p) })
            }
        }
    }
}
/// `OnceLock` in one flat table.
struct Flat(Box<[OnceLock<Body>]>);
impl Way for Flat {
    fn new() -> Self {
        Flat((0..N).map(|_| OnceLock::new()).collect())
    }
    fn read(&self, i: usize) -> u64 {
        look(self.0[i].get_or_init(|| body(i)))
    }
}
struct FlatBox(Box<[OnceLock<Box<Body>>]>);
impl Way for FlatBox {
    fn new() -> Self {
        FlatBox((0..N).map(|_| OnceLock::new()).collect())
    }
    fn read(&self, i: usize) -> u64 {
        look(self.0[i].get_or_init(|| Box::new(body(i))))
    }
}
/// As slot.rs is now: stretches, who makes it, a newer one behind it.
#[derive(Default)]
struct Slot {
    value: OnceLock<Box<Body>>,
    _maker: AtomicU32,
    newer: OnceLock<Box<Slot>>,
}
struct Ours(Pages<Slot>);
impl Way for Ours {
    fn new() -> Self {
        Ours(pages())
    }
    fn read(&self, i: usize) -> u64 {
        let mut s = at(&self.0, i);
        while let Some(n) = s.newer.get() {
            s = n;
        }
        look(s.value.get_or_init(|| Box::new(body(i))))
    }
}
/// The idea of slotmap, for several threads: a version in the key and in the place; a stale key finds nothing.
#[derive(Default)]
struct Place {
    version: AtomicU32,
    value: OnceLock<Box<Body>>,
}
struct Versions(Pages<Place>, Box<[(u32, u32)]>);
impl Way for Versions {
    fn new() -> Self {
        Versions(pages(), (0..N as u32).map(|i| (i, 0)).collect())
    }
    fn read(&self, i: usize) -> u64 {
        let (row, version) = self.1[i];
        let p = at(&self.0, row as usize);
        if p.version.load(Acquire) != version {
            return 0;
        }
        look(p.value.get_or_init(|| Box::new(body(i))))
    }
}
/// The same without stretches.
struct FlatVersions(Box<[Place]>, Box<[(u32, u32)]>);
impl Way for FlatVersions {
    fn new() -> Self {
        FlatVersions(
            (0..N).map(|_| Place::default()).collect(),
            (0..N as u32).map(|i| (i, 0)).collect(),
        )
    }
    fn read(&self, i: usize) -> u64 {
        let (row, version) = self.1[i];
        let p = &self.0[row as usize];
        if p.version.load(Acquire) != version {
            return 0;
        }
        look(p.value.get_or_init(|| Box::new(body(i))))
    }
}
/// A slot that knows who makes it, in one flat table: slot.rs without stretches and without a newer one.
#[derive(Default)]
struct Known {
    value: OnceLock<Box<Body>>,
    _maker: AtomicU32,
}
struct FlatKnown(Box<[Known]>);
impl Way for FlatKnown {
    fn new() -> Self {
        FlatKnown((0..N).map(|_| Known::default()).collect())
    }
    fn read(&self, i: usize) -> u64 {
        look(self.0[i].value.get_or_init(|| Box::new(body(i))))
    }
}
/// Each crate has a flat table of its own: 300 crates, the number of a fn has both.
struct Crates(Box<[Box<[OnceLock<Box<Body>>]>]>, Box<[(u16, u32)]>);
impl Way for Crates {
    fn new() -> Self {
        let per = N.div_ceil(300);
        Crates(
            (0..300).map(|_| (0..per).map(|_| OnceLock::new()).collect()).collect(),
            (0..N).map(|i| ((i / per) as u16, (i % per) as u32)).collect(),
        )
    }
    fn read(&self, i: usize) -> u64 {
        let (c, row) = self.1[i];
        look(self.0[c as usize][row as usize].get_or_init(|| Box::new(body(i))))
    }
}
/// One pointer for each place, as small as today, from a crate that is much used and tested.
struct Race(Box<[once_cell::race::OnceBox<Body>]>);
impl Way for Race {
    fn new() -> Self {
        Race((0..N).map(|_| once_cell::race::OnceBox::new()).collect())
    }
    fn read(&self, i: usize) -> u64 {
        look(self.0[i].get_or_init(|| Box::new(body(i))))
    }
}
/// slotmap when nobody adds any more, so without a lock. It is filled by one thread before.
struct Frozen(
    slotmap::SlotMap<slotmap::DefaultKey, Box<Body>>,
    Box<[slotmap::DefaultKey]>,
);
impl Way for Frozen {
    fn new() -> Self {
        let mut m = slotmap::SlotMap::new();
        let k = (0..N).map(|i| m.insert(Box::new(body(i)))).collect();
        Frozen(m, k)
    }
    fn read(&self, i: usize) -> u64 {
        look(&self.0[self.1[i]])
    }
}
/// slotmap itself behind a lock, with the way from a fn to its key.
struct Map<const HELD: bool>(
    RwLock<slotmap::SlotMap<slotmap::DefaultKey, Box<Body>>>,
    Box<[OnceLock<slotmap::DefaultKey>]>,
);
impl<const HELD: bool> Way for Map<HELD> {
    const SLOW: bool = true;
    fn new() -> Self {
        Map(Default::default(), (0..N).map(|_| OnceLock::new()).collect())
    }
    fn read(&self, i: usize) -> u64 {
        let k = *self.1[i].get_or_init(|| self.0.write().unwrap().insert(Box::new(body(i))));
        look(&self.0.read().unwrap()[k])
    }
    fn batch(&self, l: &[usize]) -> u64 {
        if !HELD || l.iter().any(|i| self.1[*i].get().is_none()) {
            return l.iter().map(|i| self.read(*i)).sum();
        }
        let m = self.0.read().unwrap();
        l.iter().map(|i| look(&m[*self.1[*i].get().unwrap()])).sum()
    }
}
/// A lock for each place.
struct Locks(Box<[RwLock<Option<Box<Body>>>]>);
impl Way for Locks {
    const SLOW: bool = true;
    fn new() -> Self {
        Locks((0..N).map(|_| RwLock::default()).collect())
    }
    fn read(&self, i: usize) -> u64 {
        if let Some(b) = &*self.0[i].read().unwrap() {
            return look(b);
        }
        look(self.0[i].write().unwrap().get_or_insert_with(|| Box::new(body(i))))
    }
}
struct Parking(Box<[parking_lot::RwLock<Option<Box<Body>>>]>);
impl Way for Parking {
    const SLOW: bool = true;
    fn new() -> Self {
        Parking((0..N).map(|_| Default::default()).collect())
    }
    fn read(&self, i: usize) -> u64 {
        if let Some(b) = &*self.0[i].read() {
            return look(b);
        }
        look(self.0[i].write().get_or_insert_with(|| Box::new(body(i))))
    }
}
struct Swap(Box<[arc_swap::ArcSwapOption<Body>]>);
impl Way for Swap {
    const SLOW: bool = true;
    fn new() -> Self {
        Swap((0..N).map(|_| Default::default()).collect())
    }
    fn read(&self, i: usize) -> u64 {
        if let Some(b) = &*self.0[i].load() {
            return look(b);
        }
        self.0[i].store(Some(Arc::new(body(i))));
        1
    }
}
/// 64 maps, each behind a mutex, that give out owners: `wbodies` today is one such.
struct Shards(Vec<Mutex<HashMap<usize, Arc<Body>>>>);
impl Way for Shards {
    const SLOW: bool = true;
    fn new() -> Self {
        Shards((0..64).map(|_| Default::default()).collect())
    }
    fn read(&self, i: usize) -> u64 {
        let b = self.0[i % 64]
            .lock()
            .unwrap()
            .entry(i)
            .or_insert_with(|| Arc::new(body(i)))
            .clone();
        look(&b)
    }
}
/// A list that only grows, boxcar, with the way from a fn to its place.
struct Grows(boxcar::Vec<Box<Body>>, Box<[OnceLock<usize>]>);
impl Way for Grows {
    fn new() -> Self {
        Grows(boxcar::Vec::new(), (0..N).map(|_| OnceLock::new()).collect())
    }
    fn read(&self, i: usize) -> u64 {
        let k = *self.1[i].get_or_init(|| self.0.push(Box::new(body(i))));
        look(&self.0[k])
    }
}

fn spread(x: usize) -> usize {
    x.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 20
}
fn all(threads: usize, f: impl Fn(usize) + Sync) -> f64 {
    let go = std::sync::Barrier::new(threads + 1);
    std::thread::scope(|s| {
        let l: Vec<_> = (0..threads)
            .map(|w| {
                let (f, go) = (&f, &go);
                s.spawn(move || {
                    go.wait();
                    f(w)
                })
            })
            .collect();
        go.wait();
        let t = Instant::now();
        l.into_iter().for_each(|h| h.join().unwrap());
        t.elapsed().as_nanos() as f64
    })
}
fn run<W: Way>(name: &str) {
    let mut line = format!("{name:34}");
    for threads in [1usize, 8, 16] {
        let (mut fill, mut read, mut hot, mut batch) = (f64::MAX, f64::MAX, f64::MAX, f64::MAX);
        for _ in 0..7 {
            let w = W::new();
            let next = AtomicUsize::new(0);
            // Each is made once; many are asked for by several threads at the same moment.
            fill = fill.min(
                all(threads, |_| loop {
                    let i = next.fetch_add(16, Relaxed);
                    if i >= N {
                        break;
                    }
                    for i in i..(i + 16).min(N) {
                        black_box(w.read(i));
                    }
                }) * threads as f64
                    / N as f64,
            );
            let per: usize = if W::SLOW { 25_600 } else { 409_600 };
            read = read.min(
                all(threads, |me| {
                    let mut x = 0;
                    for i in 0..per {
                        x ^= w.read(spread(i * 31 + me * 7_777_777) % N);
                    }
                    black_box(x);
                }) / per as f64,
            );
            hot = hot.min(
                all(threads, |me| {
                    let mut x = 0;
                    for i in 0..per {
                        x ^= w.read(spread(i + me) % 64);
                    }
                    black_box(x);
                }) / per as f64,
            );
            batch = batch.min(
                all(threads, |me| {
                    let mut l = [0; 64];
                    let mut x = 0;
                    for i in 0..per / 64 {
                        for (k, y) in l.iter_mut().enumerate() {
                            *y = spread(i * 64 + k + me * 7_777_777) % N;
                        }
                        x ^= w.batch(&l);
                    }
                    black_box(x);
                }) / per as f64,
            );
        }
        line += &format!(" | {fill:6.0} {read:6.1} {hot:7.1} {batch:6.1}");
    }
    println!("{line}");
}
fn main() {
    println!("ns per body, least of 7. fill: made by whoever is first (time of all threads together); read: any of {N}; hot: one of 64; batch: 64 at once");
    println!(
        "{:34} |  1: fill  read    hot  batch |  8: fill  read    hot  batch | 16: fill  read    hot  batch",
        ""
    );
    run::<Raw>("raw pointers (today)");
    run::<Flat>("OnceLock, flat, in place");
    run::<FlatBox>("OnceLock, flat, boxed");
    run::<Ours>("slot.rs: stretches, newer");
    run::<FlatKnown>("slot with its maker, flat");
    run::<Crates>("OnceLock, a table for each crate");
    run::<Race>("once_cell OnceBox, flat");
    run::<FlatVersions>("versions as in slotmap, flat");
    run::<Versions>("versions as in slotmap, stretches");
    run::<Frozen>("slotmap, frozen, no lock");
    run::<Grows>("boxcar + OnceLock");
    run::<Swap>("arc-swap, guard");
    run::<Map<true>>("slotmap in RwLock, held for batch");
    run::<Map<false>>("slotmap in RwLock, each read");
    run::<Locks>("std RwLock for each");
    run::<Parking>("parking_lot RwLock for each");
    run::<Shards>("64 mutexes with maps of Arc");
    println!(
        "bytes of a place: raw {}, OnceBox {}, OnceLock boxed {}, slot with its maker {}, slot.rs {}, versions {}",
        size_of::<AtomicPtr<Body>>(),
        size_of::<once_cell::race::OnceBox<Body>>(),
        size_of::<OnceLock<Box<Body>>>(),
        size_of::<Known>(),
        size_of::<Slot>(),
        size_of::<Place>()
    );
}
