//! The pointers that the loader fills in.
use super::{commands::Bytes, Program, PAGE};
use crate::{cg::Gen, glob::*, link::align_up, memory::Stretch, objs::*, unwind::part};

/// The pointers in the data of the program.
pub(super) struct Pointers {
    /// Those that the loader fills in: where they are, in order, and what is there until then.
    slots: Vec<(usize, u64)>,
    /// What it leaves alone: numbers, which do not move.
    numbers: Vec<(usize, u64)>,
    /// What tells the loader about them.
    pub fixups: Vec<u8>,
}

impl Pointers {
    pub fn new<C: Gen>(p: &Program<C>) -> Pointers {
        let mut slots: Vec<(usize, u64)> = (0..p.needs.names.len()).map(|i| (p.pointer_to(i), bind(p, i, 0))).collect();
        let mut numbers = vec![];
        add_those_of_c(p, &mut slots);
        if let Some(bootstrap) = p.needs.bootstrap {
            // Descriptors: a fn, a key that the loader makes, and where the static is among those of a thread.
            for &(object, at) in &p.at.thread.objects {
                let descriptor = p.at.object_at[object].offset();
                slots.push((descriptor, bind(p, bootstrap, 0)));
                numbers.push((descriptor + 16, (at - p.at.thread.at) as u64));
            }
        }
        for &i in &p.at.objects {
            let Some(from) = p.at.thread.bytes(i, p.at.object_at[i]) else {
                continue;
            };
            for &(offset, to, add) in &p.g.ob(i).relocs {
                let (at, add) = (from + offset as usize, add as i32 as i64);
                if let Some(x) = p.needs.statics.iter().find(|x| x.0 == to as usize) {
                    slots.push((at, bind(p, x.1, add)));
                    continue;
                }
                let to = p.at.object_at[to as usize];
                match to.number() {
                    None => slots.push((at, (to.offset() as u64).wrapping_add_signed(add))),
                    Some(n) => numbers.push((at, n.wrapping_add_signed(add))),
                }
            }
        }
        if p.unwinds {
            slots.push((p.personality_at, p.unwinding(part::PERSONALITY) as u64));
        }
        slots.sort_unstable();
        slots.dedup();
        let (imports, names) = imports(p);
        let pages = (p.at.file_end - p.at.data) / PAGE;
        let fixups = chained_fixups(p.at.data, pages, &mut slots, &imports, &names, p.needs.libs.is_empty()).0;
        Pointers { slots, numbers, fixups }
    }

    pub fn write_numbers(&self, img: Stretch) {
        for (at, n) in &self.numbers {
            img.put(*at, &n.to_le_bytes());
        }
    }

    pub fn write_slots(&self, img: Stretch) {
        for (at, value) in &self.slots {
            img.put(*at, &value.to_le_bytes());
        }
    }
}

/// Those in the data of C libraries.
fn add_those_of_c<C: Gen>(p: &Program<C>, slots: &mut Vec<(usize, u64)>) {
    let c_objects = &p.needs.c_objects;
    for r in c_objects.rels.iter().filter(|r| r.kind == K::Abs) {
        let at = c_objects.at(r.sec, r.at as i64) as usize;
        // The distance to the next pointer is counted in units of 4 bytes.
        if at % 4 != 0 {
            crate::fail::unsupported(0, "unsupported: pointer in a C library that is not aligned");
        }
        let to = match &r.to {
            To::Import(i) => bind(p, *i, r.add),
            To::At(x) => (address_of(p, x) + r.add) as u64,
        };
        slots.push((at, to));
    }
}

fn address_of<C: Gen>(p: &Program<C>, x: &Spot) -> i64 {
    match x {
        Spot::Sec(s, o) => p.needs.c_objects.at(*s, *o),
        Spot::Own(f) => p.own_address(*f),
        Spot::Zero => crate::fail::unsupported(0, "unsupported: symbol with a fixed address in a C library"),
    }
}

/// A pointer to an import, or to what is in the program under its name.
fn bind<C: Gen>(p: &Program<C>, import: usize, add: i64) -> u64 {
    if let Some(x) = p.needs.c_objects.local.get(&import) {
        return (address_of(p, x) + add) as u64;
    }
    if !(0..256).contains(&add) {
        crate::fail::unsupported(0, "unsupported: address far inside a static from an `extern` block in a constant");
    }
    1 << 63 | (add as u64) << 24 | import as u64
}

/// The arguments `imports` and `names` of `chained_fixups`.
fn imports<C: Gen>(p: &Program<C>) -> (Vec<(u32, bool)>, Vec<u8>) {
    let (needs, local) = (&p.needs, &p.needs.c_objects.local);
    // The loader looks for all imports, used or not: in place of those that are in the program after all, in a C
    // library, a name that there is.
    let mut names = vec![0u8];
    if !local.is_empty() {
        names.extend(b"_exit\0");
    }
    let imports = needs
        .names
        .iter()
        .enumerate()
        .map(|(i, name)| {
            if local.contains_key(&i) {
                return (1, needs.weak.contains(&i));
            }
            let at = names.len() as u32;
            names.push(b'_');
            names.extend(name.as_bytes());
            names.push(0);
            (at, needs.weak.contains(&i))
        })
        .collect();
    (imports, names)
}

/// What the loader does to the pointers in `__DATA`: dyld_chained_fixups_header and what is behind it. The pointers of
/// a page are a chain: each has in it how far it is to the next one, and a table where the first of each page is.
/// `slots`: where the pointers are, in order, and their values, which get the distances. `imports`: for each where its
/// name begins in `names`, and whether the program can do without it.
fn chained_fixups(
    data: usize,
    pages: usize,
    slots: &mut [(usize, u64)],
    imports: &[(u32, bool)],
    names: &[u8],
    only_system: bool,
) -> Bytes {
    if pages > 0xffff {
        fail(0, "data segment too large");
    }
    const NONE_IN_PAGE: u16 = 0xffff;
    let page_of = |at: usize| (at - data) / PAGE;
    let mut first_in_page = vec![NONE_IN_PAGE; pages];
    for i in 0..slots.len() {
        let at = slots[i].0;
        let first = &mut first_in_page[page_of(at)];
        if *first == NONE_IN_PAGE {
            *first = (at % PAGE) as u16;
        }
        if let Some(next) = slots.get(i + 1).map(|x| x.0).filter(|next| page_of(*next) == page_of(at)) {
            slots[i].1 |= ((next - at) as u64 / 4) << 51;
        }
    }

    let mut b = Bytes::default();
    let starts = 32;
    let segment = 24; // counted from `starts`
    let segment_size = 22 + 2 * pages;
    let imports_at = align_up(starts + segment + segment_size, 4);
    let names_at = imports_at + 4 * imports.len();
    // Version, where the parts are, the imports in format 1 (32 bits each), names not compressed.
    b.u32s(&[0, starts as u32, imports_at as u32, names_at as u32, imports.len() as u32, 1, 0, 0]);
    // For each of the four segments where its table is.
    b.u32s(&[4, 0, 0, segment as u32, 0, 0]);
    debug_assert_eq!(b.0.len(), starts + segment);
    b.u32(segment_size as u32);
    b.u16(PAGE as u16);
    // DYLD_CHAINED_PTR_64_OFFSET: pointers count from the start of the program.
    b.u16(6);
    b.u64(data as u64);
    b.u32(0);
    b.u16(pages as u16);
    for x in first_in_page {
        b.u16(x);
    }
    b.0.resize(imports_at, 0);
    // All are in libSystem, the first library; with others, whichever has the name.
    let library = if only_system { 1 } else { 0xfe };
    for &(name, is_weak) in imports {
        b.u32(library | (is_weak as u32) << 8 | name << 9);
    }
    b.0.extend(names);
    b
}
