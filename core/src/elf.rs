//! Direct ELF executable writer (x86-64 Linux, dynamically linked with glibc, and x86-64 FreeBSD). No linker, and
//! nothing of the target is needed here: symbols are looked up by name and version when the program starts. What
//! differs between the two is in `Os` and behind `is_freebsd`.
//!
//! The file, in the order of its bytes. In the first two parts a thing has the same offset in the file as in memory, so
//! that the code below has only one number for both; the third has two, `tables_offset` and `tables_address`.
//!
//! - Can be read and run: headers; the code of the program; `Routines`, code that is made here; texts and other
//!   constants without pointers.
//! - Can be written: a pointer for each import; `.dynamic`; the variables of `Os::vars`; what `rt_report` remembers;
//!   data of C libraries; what each thread gets a copy of; all other data. Behind that, only in memory, large zeros.
//! - Can be read: tables for the loader and for the unwinder.
//! - Not loaded, and only with a table of symbols: that, the names of the sections, what `-g` adds, section headers.
use crate::memory::Stretch;
use crate::{cg::*, glob::*, link::*, unwind::part, util::*};
use std::sync::atomic::Ordering::*;

mod code;
mod format;
mod names;
mod needs;
mod system;
mod tables;
mod versions;

pub use system::{of_system, BSD};

use code::*;
use format::*;
use names::Names;
use needs::Needs;
use system::*;
use tables::*;

const PAGE: usize = 0x1000;

/// Makes the program and gives its bytes. First it is found out what the program needs from elsewhere, for the number
/// of imports decides where everything is. Then the tables are made that say where things are, and at last all is
/// written into the image, the code by several threads.
pub fn link<C: Gen>(g: &G, cgs: &[C], fnpos: &VArr<FnPlace, FnId>, o: Order, threads: usize) -> Stretch {
    let p = Program::new(g, cgs, fnpos, o, threads);
    crate::subt("place");
    let tables = Tables::new(&p);
    crate::subt("tables");
    let names = g.symbols.then(|| Names::new(&p, tables.file_end()));
    let total = names.as_ref().map_or(tables.file_end(), |n| n.end);

    let site = Site::new(cgs, &p.at.batches, &p.at.bases, total, threads);
    let img = site.img;
    crate::subt(" room");
    img.put(0, &p.headers(&tables, names.as_ref()));
    p.write_routines(img);
    p.write_data(img, &tables.numbers);
    crate::subt(" objects");
    tables.write(&p, img);
    crate::subt(" unwind");
    if let Some(names) = &names {
        names.write(&p, &tables, img);
    }
    crate::subt(" lines copied");
    drop((names, tables));
    crate::subt("data");
    p.write_code(&site);
    img
}

/// A program of which it is known what is in it and where that is.
struct Program<'a, C> {
    g: &'a G,
    os: &'static Os,
    is_freebsd: bool,
    cgs: &'a [C],
    fnpos: &'a VArr<FnPlace, FnId>,
    threads: usize,
    /// See `Order`.
    tries: bool,
    core_panics: bool,
    unwinds: bool,
    /// Has it tables for the unwinder?
    has_frames: bool,
    needs: Needs<'a>,
    at: Place,
    routines: Routines,
    /// The frames of these, as `Emit::word` has them, for the unwinder.
    frames_of_routines: Vec<(u32, u32, Vec<u8>)>,
    /// Where libraries are looked for.
    runpath: String,
    /// What the data begins with, behind the pointers to the imports: the table for the loader, with so many entries,
    /// `Os::vars`, and what `rt_report` remembers.
    dynamic_at: usize,
    dynamic_count: usize,
    vars_at: usize,
    state_at: usize,
}

impl<'a, C: Gen> Program<'a, C> {
    fn new(g: &'a G, cgs: &'a [C], fnpos: &'a VArr<FnPlace, FnId>, mut o: Order, threads: usize) -> Self {
        let is_freebsd = g.target.os == "freebsd";
        let os = if is_freebsd { &FREEBSD } else { &LINUX };
        let code_objects = std::mem::take(&mut o.code_objects);
        let mut needs = Needs::find(g, os, cgs, fnpos, &mut o, &code_objects);
        let (tries, core_panics, unwinds) = (o.tries, o.core_panics, o.unwinds);
        let has_frames = o.unwinds || o.walks;
        let imports = needs.names.len();

        let runpath = g.orders.link.rpath.join(":");
        // The number of entries has to be known before they are made: 12 are always there.
        let dynamic_count = 12
            + !runpath.is_empty() as usize
            + needs.versions.files.len()
            + is_freebsd as usize
            + needs.libs.len()
            + 2 * LISTS_OF_FNS.iter().filter(|x| needs.c_objects.list(x.0).size != 0).count();
        let report_size = needs.panics.as_ref().map_or(0, |p| p.size(REPORT_CODE));
        let routines = Routines::new(imports, report_size, needs.parts.len(), tries || core_panics);

        // Counted from the start of the data.
        let dynamic_at = imports * 8;
        let vars_at = dynamic_at + dynamic_count * 16;
        let state_at = vars_at + needs.vars.len() * 8;
        let pointers_end = state_at + needs.panics.is_some() as usize * 8;

        let c_objects = &mut needs.c_objects;
        let room_for_c = if c_objects.text == 0 {
            0
        } else {
            c_objects.align + c_objects.text
        };
        // Position-independent, like what rustc makes. The code always is; only pointers in data need the loader.
        let mut at = place(
            g,
            o,
            &code_objects,
            fnpos,
            Shape {
                numbers: &needs.numbers,
                header: crate::macho::HEADER_ROOM,
                stub: STUB,
                extra: routines.end + room_for_c,
                data_head: align_up(pointers_end, c_objects.align) + c_objects.data,
                page: PAGE,
                descriptor: 0,
                thread_statics: std::mem::take(&mut needs.thread_statics),
                thread_of_c: (c_objects.thread_size, c_objects.thread_align),
            },
        );
        if c_objects.align > PAGE {
            crate::fail::unsupported(0, "unsupported: section of a C library with an alignment of more than a page");
        }
        if at.memory_end > 2 << 30 {
            fail(0, "program too large");
        }
        let routines = routines.moved(at.extra);
        c_objects.text_at = align_up(routines.end, c_objects.align);
        c_objects.data_at = at.data + align_up(pointers_end, c_objects.align);
        // From here on with those of the program.
        (c_objects.thread_size, c_objects.thread_align) = (at.thread.size, at.thread.align);
        if let Some(panics) = &mut needs.panics {
            panics.table.place(&at.bases, routines.report + REPORT_CODE);
        }
        for &(object, import) in &needs.statics {
            at.object_at[object] = ObjectAt::in_image(pointer_at(&at, import));
        }

        let data = at.data;
        Program {
            g,
            os,
            is_freebsd,
            cgs,
            fnpos,
            threads,
            tries,
            core_panics,
            unwinds,
            has_frames,
            frames_of_routines: routines.frames(is_freebsd),
            needs,
            at,
            routines,
            runpath,
            dynamic_at: data + dynamic_at,
            dynamic_count,
            vars_at: data + vars_at,
            state_at: data + state_at,
        }
    }

    fn addresses(&self) -> CodeAddresses<'_> {
        CodeAddresses {
            g: self.g,
            batches: &self.at.batches,
            bases: &self.at.bases,
            batch_of: &self.at.batch_of,
            fnpos: self.fnpos,
            numbers: &self.needs.numbers,
            stubs: self.routines.stubs,
            stub: STUB,
        }
    }

    /// The code of one of `G::unwind_fns`.
    fn unwinding(&self, i: usize) -> usize {
        self.addresses().of(CodeRef::of_instance(self.g.unwind_fns[i].load(Relaxed)))
    }

    /// The `main` of the source.
    fn main(&self) -> usize {
        self.addresses().of(CodeRef::of_fn(self.g.main.peek().unwrap()))
    }

    /// See `link::own_address`.
    fn own_address(&self, f: LinkedBits) -> i64 {
        let addresses = self.addresses();
        own_address(self.g, f, self.fnpos, &|t| addresses.of(t), &self.at.object_at)
    }

    /// The pointer to an import, which the loader fills in before the program starts.
    fn pointer_to(&self, import: usize) -> usize {
        pointer_at(&self.at, import)
    }

    /// The headers of the file and of its segments, which are the parts of it that the loader maps or looks at.
    fn headers(&self, tables: &Tables<C>, names: Option<&Names>) -> Vec<u8> {
        let segments = self.segments(tables);
        // 64 bits, little-endian, version 1, then the system: 9 is FreeBSD.
        let mut header: Vec<u8> = b"\x7fELF\x02\x01\x01\0\0\0\0\0\0\0\0\0".to_vec();
        if self.is_freebsd {
            header[7] = 9;
        }
        header.extend(ET_DYN.to_le_bytes());
        header.extend(EM_X86_64.to_le_bytes());
        header.extend(1u32.to_le_bytes());
        for x in [self.routines.start, HEADER, names.map_or(0, |n| n.headers_at)] {
            header.extend((x as u64).to_le_bytes());
        }
        header.extend(0u32.to_le_bytes());
        // The sizes of this header and of the others with their numbers, and which section has the names of the
        // sections.
        let (sections, names_section) = names.map_or((0, 0), |n| n.numbers());
        for x in [HEADER, PROGRAM_HEADER, segments.len(), SECTION_HEADER, sections, names_section] {
            header.extend((x as u16).to_le_bytes());
        }
        for s in &segments {
            s.write(&mut header);
        }
        header
    }

    fn segments(&self, tables: &Tables<C>) -> Vec<ProgramHeader> {
        use pt::{R, W, X};
        let (at, thread) = (&self.at, &self.at.thread);
        let has_thread = thread.size != 0;
        let count = 7 + self.is_freebsd as usize + self.has_frames as usize + has_thread as usize;
        let interp = self.os.interp.len();
        let data_size = at.data_end - at.data;
        let stack = self.g.orders.link.stack.unwrap_or(0) as usize;
        let mut segments = vec![
            ProgramHeader::new(pt::PHDR, R, HEADER, HEADER, PROGRAM_HEADER * count, 8),
            ProgramHeader::new(pt::INTERP, R, tables.offset, tables.address, interp, 1),
            ProgramHeader::new(pt::LOAD, R | X, 0, 0, at.constants_end, PAGE),
            ProgramHeader {
                size: at.memory_end - at.data,
                ..ProgramHeader::new(pt::LOAD, R | W, at.data, at.data, data_size, PAGE.max(at.align))
            },
            ProgramHeader::new(pt::LOAD, R, tables.offset, tables.address, tables.size, PAGE),
            ProgramHeader::new(pt::DYNAMIC, R | W, self.dynamic_at, self.dynamic_at, self.dynamic_count * 16, 8),
            // Without X: what is on the stack cannot be run.
            ProgramHeader { size: stack, ..ProgramHeader::new(pt::GNU_STACK, R | W, 0, 0, 0, 16) },
        ];
        if has_thread {
            segments.push(ProgramHeader {
                size: thread.size,
                ..ProgramHeader::new(pt::TLS, R, thread.at, thread.at, thread.file, thread.align)
            });
        }
        let table =
            |kind, at: usize, size| ProgramHeader::new(kind, R, tables.offset + at, tables.address + at, size, 4);
        if let Some(note_at) = tables.note_at {
            segments.push(table(pt::NOTE, note_at, size_of_val(&NOTE)));
        }
        if let Some(Frames { tables, at }) = &tables.frames {
            segments.push(table(pt::GNU_EH_FRAME, *at, tables.sizes().0));
        }
        debug_assert_eq!(segments.len(), count);
        segments
    }

    /// The code that is made here.
    fn write_routines(&self, img: Stretch) {
        let (needs, routines) = (&self.needs, &self.routines);
        let put_code = |asm: Asm| img.put(asm.at, &asm.bytes);
        for i in 0..needs.names.len() {
            let mut stub = Asm::new(routines.stubs + i * STUB);
            stub.op_to(&[0xff, 0x25], self.pointer_to(i)); // jmp [pointer]
            put_code(stub);
        }
        for (k, x) in needs.parts.iter().enumerate() {
            let mut part = Asm::new(routines.parts + k * PART);
            part.op(x.before);
            part.op_to(&[0xff, 0x25], self.pointer_to(x.to)); // jmp [pointer]
            put_code(part);
        }
        if let Some(q) = &needs.panics {
            let table = routines.report + REPORT_CODE;
            img.put(table, &q.table.b);
            let report = Report {
                rt_report: self.addresses().of(q.report),
                table,
                state: self.state_at,
                message: self.unwinding(part::MESSAGE),
                start: self.unwinding(part::START),
                write: self.pointer_to(q.write),
                abort: self.pointer_to(q.abort),
            };
            put_code(report_code(routines.report, false, &report));
            put_code(report_code(routines.report + REPORT_CODE / 2, true, &report));
        } else {
            let mut asm = Asm::new(routines.report);
            if self.core_panics {
                begin_unwinding(&mut asm, self.unwinding(part::START));
            } else {
                end_program(&mut asm, self.pointer_to(needs.end));
            }
            put_code(asm);
        }
        if self.unwinds {
            put_code(around_main(routines.wrappers, self.main(), self.unwinding(part::MAIN)));
        }
        if self.tries {
            put_code(attempt(routines.wrappers + TRY));
        }
        let main = if self.unwinds { routines.wrappers } else { self.main() };
        let start = self.pointer_to(needs.start);
        put_code(if self.is_freebsd {
            start_on_freebsd(routines.start, main, start, self.pointer_to(needs.exit))
        } else {
            start_on_linux(routines.start, main, start)
        });
    }

    /// Data and what C libraries bring. `numbers` are in place of pointers that need no loader.
    fn write_data(&self, img: Stretch, numbers: &[(usize, u64)]) {
        let (g, at, thread) = (self.g, &self.at, &self.at.thread);
        let stub_of = |i: usize| (self.routines.stubs + i * STUB) as i64;
        self.needs
            .c_objects
            .put(img, &|f| self.own_address(f), &stub_of, &|i| self.pointer_to(i) as i64);
        for &i in &at.objects {
            // Large zeros are behind the end of the file.
            let place = at.object_at[i];
            if !place.is_left_out() && place.number().is_none() && place.offset() < at.file_end {
                img.put(place.offset(), &g.ob(i).bytes);
            }
        }
        for &(i, place) in thread.objects.iter().filter(|x| x.1 < thread.at + thread.file) {
            img.put(place, &g.ob(i).bytes);
        }
        for (place, n) in numbers {
            img.put(*place, &n.to_le_bytes());
        }
    }

    /// Each batch is copied to its place, then what it refers to is filled in.
    fn write_code(&self, site: &Site) {
        let (g, img, bases) = (self.g, site.img, &self.at.bases[..]);
        let (addresses, routines) = (self.addresses(), &self.routines);
        let code = |t: CodeRef| addresses.of(t);
        each_batch(self.threads, bases, |i| {
            let b = &self.at.batches[i];
            site.copy(self.cgs, b, i, bases[i]);
            for r in b.relocs(self.cgs) {
                let offset = (r.at - b.start) as usize;
                let field = bases[i] + offset;
                let to = match r.refers_to() {
                    RelocTarget::Code(x) => {
                        let f = x.as_fn().filter(|f| !g.fns[*f].has_body());
                        // Not 0 only for a place within the code of a `global_asm!`, see `asm::far_entry`.
                        let within = img.word(field) as usize;
                        within
                            + match f {
                                // Calls of imports go through the pointer at once, not through the stub.
                                Some(f) if g.meant(f).is_none() => self.pointer_to(self.needs.numbers.of(f)),
                                // It was only declared when this code of an image was made, and is in the program
                                // after all.
                                Some(f) if f < g.base.fns || g.win.no != 0 => {
                                    no_pointer(img, field);
                                    code(x)
                                }
                                _ => code(x),
                            }
                    }
                    RelocTarget::Address(x) => code(x),
                    RelocTarget::Object(x) => match self.at.object_at[x].number() {
                        None => self.at.object_at[x].offset(),
                        Some(n) => {
                            // One in the copies of a thread is already asked for as a number.
                            if !self.at.object_at[x].is_of_thread() {
                                load_number(img, field);
                            }
                            img.put_word(field, n as u32);
                            continue;
                        }
                    },
                    RelocTarget::Routine(ROUTINE_PANIC) => routines.report,
                    RelocTarget::Routine(ROUTINE_LOCATE) => routines.report + REPORT_CODE / 2,
                    RelocTarget::Routine(_) => routines.wrappers + TRY,
                };
                // The distance from the end of the instruction, which is that of the field.
                let distance = to as i32 - (field + 4) as i32;
                img.put_word(field, distance as u32);
            }
        });
    }
}

/// The data begins with a pointer for each import.
fn pointer_at(at: &Place, import: usize) -> usize {
    at.data + import * 8
}
