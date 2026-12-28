//! Where everything in a program is.
use super::{show::show_addresses, *};

/// What a format needs.
pub struct Shape<'a> {
    /// Of the imports, for their stubs.
    pub numbers: &'a Numbers,
    /// Room for its header, in front of the code.
    pub header: usize,
    /// Size of the stub of an imported fn. The stubs begin the `extra` bytes that the format has behind the code.
    pub stub: usize,
    pub extra: usize,
    /// Bytes in front of the data.
    pub data_head: usize,
    pub page: usize,
    /// Size of what stands for a static of which each thread has a copy, 0: nothing does.
    pub descriptor: usize,
    /// The statics of which each thread has a copy, from `thread_statics`.
    pub thread_statics: Vec<usize>,
    /// Size and alignment of what C libraries have for each thread, right in front of the data.
    pub thread_of_c: (usize, usize),
}

/// What the copies of each thread begin with, at `at` in the data. Of `size` bytes `file` are there, the others are
/// zeros.
#[derive(Default)]
pub struct Threads {
    /// Each object, and where its bytes are.
    pub objects: Vec<(usize, usize)>,
    pub at: usize,
    pub file: usize,
    pub size: usize,
    pub align: usize,
    /// Where the descriptors are.
    pub descriptors: usize,
}

impl Threads {
    /// Where the bytes of object `i` are, whose address is `at`: nowhere if it is left out or a number.
    #[inline]
    pub fn bytes(&self, i: usize, at: ObjectAt) -> Option<usize> {
        let first_value = self.objects.iter().find(|x| x.0 == i).map(|x| x.1);
        first_value.or_else(|| (!at.is_left_out() && at.number().is_none()).then(|| at.offset()))
    }
}

/// Where everything goes, as offsets from the start of the image, which is also the file up to `file_end`:
/// ```text
/// header | code of the batches | extra | constants | (page) data | (page) zeros | (page)
///                              ^ extra ^ constants ^           ^ data_end       ^
///                                                constants_end | file_end       memory_end
///                                                       ^ data
/// ```
/// Constants are what nobody writes to and the loader need not fill in: they are in pages with the code.
pub struct Place {
    pub thread: Threads,
    /// The objects that may have an address, but for those that stand for code.
    pub objects: Vec<usize>,
    pub batches: Vec<Batch>,
    /// By batch: where it is.
    pub bases: Vec<usize>,
    pub batch_of: BatchOf,
    pub extra: usize,
    pub constants: usize,
    pub constants_end: usize,
    pub data: usize,
    pub data_end: usize,
    pub file_end: usize,
    pub memory_end: usize,
    /// The largest alignment of a static, or 0.
    pub align: usize,
    /// By object.
    pub object_at: Vec<ObjectAt>,
}

/// Where an object is, in 8 bytes: an offset in the image, or a number that nobody moves, or nowhere. Whoever asks the
/// object itself makes the image build it.
#[derive(Clone, Copy, PartialEq)]
#[repr(transparent)]
pub struct ObjectAt(u64);

impl ObjectAt {
    pub const LEFT_OUT: ObjectAt = ObjectAt(0);
    /// Only while `place` works: it is known who gives it a place.
    const LATER: ObjectAt = ObjectAt(1);
    /// It is a number.
    const NUMBER: u64 = 1 << 63;
    /// With this bit besides, it is that of a copy, from the register that says where those of a thread are.
    const THREAD: u64 = 1 << 62;

    pub fn in_image(offset: usize) -> ObjectAt {
        ObjectAt(offset as u64)
    }
    /// The address of what is nowhere, see `Obj::nowhere`.
    fn fixed(address: u32) -> ObjectAt {
        ObjectAt(Self::NUMBER | address as u64)
    }
    fn of_thread(distance: u32) -> ObjectAt {
        ObjectAt(Self::NUMBER | Self::THREAD | distance as u64)
    }
    #[inline(always)]
    pub fn is_left_out(self) -> bool {
        self == Self::LEFT_OUT
    }
    /// If it is a number: that, for a pointer in data. Its low half is what code takes.
    #[inline(always)]
    pub fn number(self) -> Option<u64> {
        (self.0 & Self::NUMBER != 0).then_some(self.0 & !Self::NUMBER)
    }
    #[inline(always)]
    pub fn is_of_thread(self) -> bool {
        self.0 & Self::THREAD != 0
    }
    /// Its offset in the image, if it is no number; 0 if it is left out.
    #[inline(always)]
    pub fn offset(self) -> usize {
        debug_assert!(self.number().is_none());
        self.0 as usize
    }
}

/// Finds the address of any code.
#[derive(Clone, Copy)]
pub struct CodeAddresses<'a> {
    pub g: &'a G,
    pub batches: &'a [Batch],
    pub bases: &'a [usize],
    pub batch_of: &'a BatchOf,
    pub fnpos: &'a VArr<FnPlace, FnId>,
    /// Of the imports, and where their stubs are, and the size of one.
    pub numbers: &'a Numbers,
    pub stubs: usize,
    pub stub: usize,
}

impl CodeAddresses<'_> {
    /// Of an imported fn it is that of its stub.
    #[inline]
    pub fn of(&self, code: CodeRef) -> usize {
        if let Some(i) = code.as_instance() {
            return self.of_instance(i);
        }
        let number = FnId::at(code.bits());
        let f = &self.g.fns[number];
        if let Some(own) = self.g.meant(number) {
            return self.of(CodeRef::of_fn(own));
        }
        if !f.has_body() {
            return self.stubs + self.numbers.of(number) * self.stub;
        }
        match self.fnpos[number].get() {
            Where::Batch { batch, at } => self.bases[batch.row()] + (at - self.batches[batch.row()].start) as usize,
            Where::Instance(i) => self.of_instance(i),
            Where::Unmade => unreachable!("a fn that is called has code"),
        }
    }

    #[inline]
    fn of_instance(&self, i: u32) -> usize {
        self.bases[self.batch_of.get(i).expect("code that is called is in the program").row()]
    }

    /// Code that only fns nobody calls take the address of is not there.
    fn is_there(&self, code: CodeRef) -> bool {
        match code.as_instance() {
            Some(i) => self.batch_of.get(i).is_some(),
            None => self.fnpos[FnId::at(code.bits())] != FnPlace::UNMADE,
        }
    }
}

/// With `-Z layout-seed=N`, for timings: some bytes in front of each batch, less than a line of the cache, others for
/// each N. The code is the same and in the same order, only elsewhere: how fast a program is must not be judged by one
/// place of its code. Then each fn is a batch of its own. Without a seed there are none.
struct Gaps {
    state: Option<u64>,
    /// Where instructions may begin.
    step: usize,
}

impl Gaps {
    fn new(g: &G) -> Self {
        let step = if g.target.arch == crate::target::Arch::Arm64 {
            4
        } else {
            1
        };
        Gaps { state: g.layout, step }
    }

    /// Splitmix64.
    fn next(&mut self) -> usize {
        let Some(s) = &mut self.state else { return 0 };
        *s = s.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let x = (*s ^ *s >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let x = (x ^ x >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((x ^ x >> 31) & 63) as usize / self.step * self.step
    }
}

/// Large and all zeros: takes no room in the file.
pub fn is_large_zero(o: &Obj) -> bool {
    o.bytes.len() >= 4096 && o.relocs.is_empty() && o.bytes.chunks(64).all(|c| c.iter().fold(0, |a, b| a | b) == 0)
}

/// Pairs of a constant and the first one that is equal to it. They are one object: programs compare addresses of some,
/// such as those of `RawWakerVTable`s. Large ones are not looked at.
pub fn equal_constants(g: &G, objects: impl Iterator<Item = usize>) -> Vec<(usize, usize)> {
    use std::{collections::hash_map::Entry, hash::BuildHasher};
    let mut equal = vec![];
    let mut seen = crate::HashMap::<u64, usize, Bh>::default();
    for i in objects {
        let o = g.ob(i);
        if !o.val || o.var || o.own.is_some() || o.bytes.is_empty() || o.bytes.len() > 256 {
            continue;
        }
        match seen.entry(Bh::default().hash_one((&o.bytes, &o.relocs, o.align))) {
            Entry::Occupied(e) => {
                let x = g.ob(*e.get());
                if (&x.bytes, &x.relocs, x.align, &x.unset) == (&o.bytes, &o.relocs, o.align, &o.unset) {
                    equal.push((i, *e.get()));
                }
            }
            Entry::Vacant(e) => {
                e.insert(i);
            }
        }
    }
    equal
}

/// The statics of the program of which each thread has a copy.
pub fn thread_statics(g: &G, o: &Order) -> Vec<usize> {
    (g.base.objs as usize..g.nstr1.peek() as usize)
        .chain(o.literals.iter().copied())
        .filter(|i| {
            let o = g.ob(*i);
            o.own.is_some_and(|own| g.consts[own].tls) && !o.bytes.is_empty()
        })
        .collect()
}

/// The largest alignment of these objects, or 0.
pub fn largest_align(g: &G, objects: &[usize]) -> usize {
    objects.iter().map(|i| g.ob(*i).align as usize).fold(0, usize::max)
}

/// Places the statics of which threads have copies at the start of the data, which has grown to `data_end`, behind
/// those of C libraries.
#[cold]
fn place_thread_statics(
    g: &G,
    mut statics: Vec<usize>,
    (size, align): (usize, usize),
    descriptor: usize,
    data_end: &mut usize,
    object_at: &mut [ObjectAt],
) -> Threads {
    // Zeros come last: they need not be in the file. In Mach-O they are, as `macho.rs` has no section for them.
    let is_blank = |i: usize| descriptor == 0 && g.ob(i).relocs.is_empty() && g.ob(i).bytes.iter().all(|b| *b == 0);
    statics.sort_by_key(|i| is_blank(*i));
    let align = largest_align(g, &statics).max(align).max(8);
    if size == 0 {
        *data_end = align_up(*data_end, align);
    }
    let mut t = Threads { objects: vec![], at: *data_end - size, file: size, size, align, descriptors: 0 };
    for i in statics {
        let o = g.ob(i);
        t.size = align_up(t.size, o.align as usize);
        t.objects.push((i, t.at + t.size));
        t.size += o.bytes.len();
        if !is_blank(i) {
            t.file = t.size;
        }
    }
    *data_end = t.at + t.file;

    if descriptor != 0 {
        // Code calls a fn in the descriptor (a fn, a key and where the copy is among those of a thread) for the
        // address.
        if !t.objects.is_empty() {
            *data_end = align_up(*data_end, 8);
            t.descriptors = *data_end;
            for x in &t.objects {
                object_at[x.0] = ObjectAt::in_image(*data_end);
                *data_end += descriptor;
            }
        }
    } else {
        // Those of the program itself end where that register points to, so these are below 0.
        let end = align_up(t.size, align);
        for x in &t.objects {
            object_at[x.0] = ObjectAt::of_thread((x.1 - t.at).wrapping_sub(end) as u32);
        }
    }
    t
}

/// Gives everything its place. Objects come in the order of the source, then in that of their first use: those of
/// bodies were numbered in whatever order the workers met them. That makes the output reproducible and drops those
/// used only by dead code.
pub fn place(g: &G, o: Order, code_objects: &[(u32, CodeRef)], fnpos: &VArr<FnPlace, FnId>, shape: Shape) -> Place {
    let Order { batches, literals, batch_of, .. } = o;
    let (bases, extra) = place_code(g, &batches, shape.header);
    if std::env::var_os("MAP").is_some() {
        show_addresses(g, &batches, &bases, &batch_of, fnpos);
    }
    let mut p = Placer {
        g,
        own: g.base.objs as usize..g.nstr1.peek() as usize,
        literals: &literals,
        at: extra + shape.extra,
        align: 0,
        object_at: vec![ObjectAt::LEFT_OUT; g.objs.len()],
    };
    let code = CodeAddresses {
        g,
        batches: &batches,
        bases: &bases,
        batch_of: &batch_of,
        fnpos,
        numbers: shape.numbers,
        stubs: extra,
        stub: shape.stub,
    };
    for &(object, c) in code_objects {
        if code.is_there(c) {
            p.object_at[object as usize] = ObjectAt::in_image(code.of(c));
        }
    }
    let equal = equal_constants(g, p.objects());
    for &(i, _) in &equal {
        p.object_at[i] = ObjectAt::LATER;
    }
    let sections = sections(g);
    for s in &sections {
        for i in s.objects(g).into_iter().chain(s.bounds.iter().map(|b| b.object)) {
            p.object_at[i] = ObjectAt::LATER;
        }
    }

    let constants = p.at;
    p.place_constants();
    let constants_end = p.at;

    // What each thread has a copy of, the sections that somebody asks for, the rest.
    let data = align_up(p.at, shape.page);
    p.at = data + shape.data_head;
    let thread = if shape.thread_statics.is_empty() && shape.thread_of_c.0 == 0 {
        Threads::default()
    } else {
        let (statics, descriptor) = (shape.thread_statics, shape.descriptor);
        place_thread_statics(g, statics, shape.thread_of_c, descriptor, &mut p.at, &mut p.object_at)
    };
    p.align = thread.align;
    for s in &sections {
        p.place_section(s);
    }
    let zeros = p.place_data();
    let data_end = p.at;

    // Zeros are not in the file.
    let file_end = align_up(p.at, shape.page);
    p.at = file_end;
    p.place_zeros(&zeros);

    for &(i, first) in &equal {
        p.object_at[i] = p.object_at[first];
    }
    let Placer { own, at, align, object_at, .. } = p;
    let mut objects = literals;
    objects.extend(own);
    Place {
        thread,
        objects,
        batches,
        bases,
        batch_of,
        extra,
        constants,
        constants_end,
        data,
        data_end,
        file_end,
        memory_end: align_up(at, shape.page),
        align,
        object_at,
    }
}

/// Where each batch is, behind a header of so many bytes, and the end of the last one.
fn place_code(g: &G, batches: &[Batch], header: usize) -> (Vec<usize>, usize) {
    let mut bases = Vec::with_capacity(batches.len());
    let mut at = header;
    let mut gaps = Gaps::new(g);
    for b in batches {
        at = crate::nudge::next(at + gaps.next(), b.fit);
        bases.push(at);
        at += b.size();
    }
    (bases, at)
}

/// The state of `place`, which gives places to objects one behind the other.
struct Placer<'a> {
    g: &'a G,
    /// The objects of the source, which are all in the program, and the others that are.
    own: std::ops::Range<usize>,
    literals: &'a [usize],
    /// Where the next one comes.
    at: usize,
    /// The largest alignment so far.
    align: usize,
    object_at: Vec<ObjectAt>,
}

impl<'a> Placer<'a> {
    fn objects(&self) -> impl Iterator<Item = usize> + use<'a> {
        self.own.clone().chain(self.literals.iter().copied())
    }

    /// Object `i` comes here, `align` bytes or a multiple of that from the start.
    fn put(&mut self, i: usize, align: usize) {
        self.at = align_up(self.at, align);
        self.object_at[i] = ObjectAt::in_image(self.at);
        self.at += self.g.ob(i).bytes.len();
    }

    /// Immutable byte strings without pointers, which are there with the code, and what is nowhere.
    fn place_constants(&mut self) {
        let g = self.g;
        for i in self.objects() {
            if !self.object_at[i].is_left_out() {
                continue;
            }
            let o = g.ob(i);
            // `static`s must stay addressable in data that can be written to.
            let is_static = || {
                if self.own.contains(&i) {
                    i >= g.nstr0.peek() as usize
                } else {
                    o.var
                }
            };
            if o.nowhere() {
                self.object_at[i] = ObjectAt::fixed(o.align);
            } else if o.align == 1 && o.relocs.is_empty() && !is_static() {
                self.put(i, 1);
            }
        }
    }

    /// The statics of a section, one behind the other, as they are a slice: no further apart than their type asks for.
    fn place_section(&mut self, s: &Section) {
        let g = self.g;
        let members = s.objects(g);
        let section_align = largest_align(g, &members).max(8);
        self.align = self.align.max(section_align);
        self.at = align_up(self.at, section_align);
        let start = self.at;
        for i in members {
            self.put(i, g.ob(i).align.max(1) as usize);
        }
        for bound in &s.bounds {
            self.object_at[bound.object] = ObjectAt::in_image(if bound.is_end { self.at } else { start });
        }
    }

    /// All that has no place yet, but for large zeros: gives those.
    fn place_data(&mut self) -> Vec<usize> {
        let g = self.g;
        let mut zeros = vec![];
        for i in self.objects() {
            if !self.object_at[i].is_left_out() {
                continue;
            }
            let o = g.ob(i);
            if (self.own.contains(&i) || o.var) && is_large_zero(o) {
                zeros.push(i);
                continue;
            }
            self.align = self.align.max(o.align as usize);
            self.put(i, o.align.max(8) as usize);
        }
        zeros
    }

    fn place_zeros(&mut self, zeros: &[usize]) {
        for &i in zeros {
            let align = self.g.ob(i).align;
            self.align = self.align.max(align as usize);
            self.put(i, align.max(16) as usize);
        }
    }
}
