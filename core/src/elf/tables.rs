//! Tables for the loader and the unwinder. They are in the file after the data, and mapped on their own.
use super::{code::*, format::*, system::NOTE, Program};
use crate::memory::Stretch;
use crate::{cg::*, glob::*, link::*, objs::*, unwind::*};

/// Offsets count from the first table, the name of the loader, which has less than 32 bytes.
pub(super) struct Tables<'a, C> {
    /// Where the first one is, in the file and in memory.
    pub offset: usize,
    pub address: usize,
    symbols: Vec<u8>,
    pub symbols_at: usize,
    pub strings: Vec<u8>,
    pub strings_at: usize,
    relocations: Vec<Relocation>,
    pub relocations_at: usize,
    needs: Vec<u8>,
    pub needs_at: usize,
    /// The versions of the symbols, and what comes behind them: on FreeBSD the note and the hash table.
    versions: Vec<u8>,
    pub versions_at: usize,
    /// Of the versions alone.
    pub versions_size: usize,
    /// On FreeBSD.
    pub note_at: Option<usize>,
    /// How many files `needs` names.
    pub files: u32,
    /// The end of these, without those for the unwinder.
    pub loader_end: usize,
    dynamic: Vec<[u64; 2]>,
    pub frames: Option<Frames<'a, C>>,
    /// The end of all.
    pub size: usize,
    /// Pointers in data that need no loader: numbers, which do not move, and where they are.
    pub numbers: Vec<(usize, u64)>,
}

/// The tables for the unwinder, and where they are.
pub(super) struct Frames<'a, C> {
    pub tables: Eh<'a, C>,
    pub at: usize,
}

/// The names in `.dynstr`.
struct Strings(Vec<u8>);

impl Strings {
    fn put(&mut self, s: &str) -> usize {
        let at = self.0.len();
        self.0.extend(s.as_bytes());
        self.0.push(0);
        at
    }
}

impl<'a, C: Gen> Tables<'a, C> {
    pub fn new(p: &'a Program<C>) -> Self {
        let mut strings = Strings(vec![0u8]);
        let symbols = symbols(p, &mut strings);
        let mut dynamic = libraries(p, &mut strings);
        let (mut versions, needs) = p.needs.versions.tables(&mut dynamic, &mut |s| strings.put(s));
        let strings = strings.0;
        let (relocations, numbers) = pointers(p);

        let (offset, address) = (p.at.file_end, p.at.memory_end);
        let symbols_at = 32;
        let strings_at = symbols_at + symbols.len();
        let relocations_at = align_up(strings_at + strings.len(), 8);
        let needs_at = relocations_at + relocations.len() * size_of::<Relocation>();
        let versions_at = needs_at + needs.len();
        let versions_size = versions.len();
        let note_at = p.is_freebsd.then(|| align_up(versions_at + versions_size, 4));
        if let Some(note_at) = note_at {
            versions.resize(note_at - versions_at, 0);
            versions.extend(NOTE.iter().chain(&hash_table(p)).flat_map(|x| x.to_le_bytes()));
            dynamic.push([dt::HASH, (address + note_at + size_of_val(&NOTE)) as u64]);
        }
        let loader_end = versions_at + versions.len();

        let table = |at: usize| (address + at) as u64;
        dynamic.extend([
            [dt::STRTAB, table(strings_at)],
            [dt::SYMTAB, table(symbols_at)],
            [dt::STRSZ, strings.len() as u64],
            [dt::SYMENT, SYMBOL as u64],
            [dt::RELA, table(relocations_at)],
            [dt::RELASZ, (needs_at - relocations_at) as u64],
            [dt::RELAENT, size_of::<Relocation>() as u64],
            [dt::FLAGS_1, dt::PIE],
            [dt::VERSYM, table(versions_at)],
            [dt::VERNEED, table(needs_at)],
            [dt::VERNEEDNUM, p.needs.versions.files.len() as u64],
            [dt::NULL, 0],
        ]);
        debug_assert_eq!(dynamic.len(), p.dynamic_count);

        let frames = p.has_frames.then(|| {
            versions.resize(align_up(loader_end, 4) - versions_at, 0);
            let end = p.routines.end as u32;
            let (batches, bases) = (&p.at.batches, &p.at.bases);
            let tables = Eh::new(p.cgs, batches, bases, &p.frames_of_routines, end, !p.unwinds, p.threads);
            Frames { tables, at: versions_at + versions.len() }
        });
        let size = frames.as_ref().map_or(loader_end, |f| f.at + f.tables.sizes().1);
        Tables {
            offset,
            address,
            symbols,
            symbols_at,
            strings,
            strings_at,
            relocations,
            relocations_at,
            needs,
            needs_at,
            versions,
            versions_at,
            versions_size,
            note_at,
            files: p.needs.versions.files.len() as u32,
            loader_end,
            dynamic,
            frames,
            size,
            numbers,
        }
    }

    /// The end of all in the file.
    pub fn file_end(&self) -> usize {
        self.offset + self.size
    }

    pub fn write(&self, p: &Program<C>, img: Stretch) {
        let put = |at: usize, b: &[u8]| img.put(self.offset + at, b);
        put_words(img, p.dynamic_at, self.dynamic.as_flattened());
        put(0, p.os.interp);
        put(self.symbols_at, &self.symbols);
        put(self.strings_at, &self.strings);
        put_words(img, self.offset + self.relocations_at, self.relocations.as_flattened());
        put(self.needs_at, &self.needs);
        put(self.versions_at, &self.versions);
        if let Some(Frames { tables, at }) = &self.frames {
            let personality = if p.unwinds { p.unwinding(part::PERSONALITY) } else { 0 };
            let addresses = p.addresses();
            let code = |t: CodeRef| addresses.of(t);
            tables.write(img, self.offset + at, self.address + at, personality, &code, p.threads);
        }
    }
}

pub(super) fn put_words(img: Stretch, at: usize, words: &[u64]) {
    for (i, x) in words.iter().enumerate() {
        img.put(at + i * 8, &x.to_le_bytes());
    }
}

/// `.dynsym`: an empty one, then the imports.
fn symbols<C: Gen>(p: &Program<C>, strings: &mut Strings) -> Vec<u8> {
    let mut table = vec![0u8; SYMBOL];
    for (i, name) in p.needs.names.iter().enumerate() {
        table.extend((strings.put(name) as u32).to_le_bytes());
        // How it is seen and what it is, a 0, the number of its section, address, size.
        if let Some(k) = p.needs.vars.iter().position(|v| *v == i) {
            // A global variable of ours. That it has a section is all that matters, not which one.
            table.extend([0x11, 0, 1, 0]);
            table.extend((p.vars_at as u64 + k as u64 * 8).to_le_bytes());
            table.extend(8u64.to_le_bytes());
        } else {
            // A fn, weak or global, from elsewhere.
            table.extend([if p.needs.weak.contains(&i) { 0x22 } else { 0x12 }, 0, 0, 0]);
            table.extend([0; 16]);
        }
    }
    table
}

/// The lists of fns for the loader, and what `.dynamic` calls them and their sizes.
pub(super) const LISTS_OF_FNS: [(ListKind, u64, u64); 3] = [
    (ListKind::AtStart, dt::INIT_ARRAY, dt::INIT_ARRAYSZ),
    (ListKind::AtEnd, dt::FINI_ARRAY, dt::FINI_ARRAYSZ),
    (ListKind::BeforeAll, dt::PREINIT_ARRAY, dt::PREINIT_ARRAYSZ),
];

/// The entries of `.dynamic` that name the libraries to load, and the lists of fns that C libraries want called.
fn libraries<C: Gen>(p: &Program<C>, strings: &mut Strings) -> Vec<[u64; 2]> {
    let mut dynamic: Vec<[u64; 2]> = vec![];
    for l in &p.needs.libs {
        dynamic.push([dt::NEEDED, strings.put(l) as u64]);
    }
    if !p.runpath.is_empty() {
        dynamic.push([dt::RUNPATH, strings.put(&p.runpath) as u64]);
    }
    let c_objects = &p.needs.c_objects;
    for (kind, list, list_size) in LISTS_OF_FNS {
        let span = c_objects.list(kind);
        if span.size != 0 {
            dynamic.push([list, (c_objects.data_at + span.at) as u64]);
            dynamic.push([list_size, span.size as u64]);
        }
    }
    dynamic
}

/// FreeBSD's loader wants a hash table to know the number of symbols, and to find ours: one list, of these alone.
fn hash_table<C: Gen>(p: &Program<C>) -> Vec<u32> {
    let imports = p.needs.names.len();
    // The number of lists and of symbols, the first of the list, then for each symbol the next one.
    let mut hash = vec![0u32; imports + 4];
    (hash[0], hash[1]) = (1, imports as u32 + 1);
    for &v in &p.needs.vars {
        hash[v + 4] = hash[2];
        hash[2] = v as u32 + 1;
    }
    hash
}

/// The pointers that the loader fills in, and those in data to a number, which need no loader.
fn pointers<C: Gen>(p: &Program<C>) -> (Vec<Relocation>, Vec<(usize, u64)>) {
    let c_objects = &p.needs.c_objects;
    let mut relocations: Vec<Relocation> = vec![];
    let address_of = |x: &Spot| match x {
        Spot::Sec(s, o) => c_objects.at(*s, *o) as u64,
        Spot::Own(f) => p.own_address(*f) as u64,
        Spot::Zero => 0,
    };
    // A pointer at `at` to an import, which may be something in a C library that is in the program.
    let bind = |at: u64, import: usize, add: u64| match c_objects.local.get(&import) {
        Some(Spot::Zero) => [at, R_NONE, 0],
        Some(x) => [at, R_RELATIVE, address_of(x) + add],
        None => [at, symbol(import) | R_64, add],
    };
    for i in 0..p.needs.names.len() {
        let at = p.pointer_to(i) as u64;
        relocations.push(match p.needs.parts.iter().position(|x| x.import == i) {
            Some(k) => [at, R_RELATIVE, (p.routines.parts + k * PART) as u64],
            None if c_objects.local.contains_key(&i) => bind(at, i, 0),
            None => [at, symbol(i) | R_GLOB_DAT, 0],
        });
    }
    for r in c_objects.rels.iter().filter(|r| r.kind == K::Abs) {
        let at = c_objects.at(r.sec, r.at as i64) as u64;
        relocations.push(match &r.to {
            To::Import(i) => bind(at, *i, r.add as u64),
            To::At(Spot::Zero) => [at, R_NONE, 0],
            To::At(x) => [at, R_RELATIVE, (address_of(x) as i64 + r.add) as u64],
        });
    }

    let mut own: Vec<(usize, u64)> = vec![];
    let mut numbers: Vec<(usize, u64)> = vec![];
    for &i in &p.at.objects {
        let Some(from) = p.at.thread.bytes(i, p.at.object_at[i]) else {
            continue;
        };
        for &(offset, to, add) in &p.g.ob(i).relocs {
            let (at, add) = (from + offset as usize, add as i32 as i64);
            if let Some(x) = p.needs.statics.iter().find(|x| x.0 == to as usize) {
                relocations.push(bind(at as u64, x.1, add as u64));
                continue;
            }
            let to = p.at.object_at[to as usize];
            match to.number() {
                None => own.push((at, (to.offset() as u64).wrapping_add_signed(add))),
                Some(n) => numbers.push((at, n.wrapping_add_signed(add))),
            }
        }
    }
    own.sort_unstable();
    own.dedup();
    relocations.extend(own.iter().map(|x| [x.0 as u64, R_RELATIVE, x.1]));
    (relocations, numbers)
}
