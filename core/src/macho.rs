//! Direct Mach-O executable writer (arm64 macOS), including the ad-hoc signature. No linker.
//!
//! The file, in the order of its bytes. Up to the large zeros a thing has the same offset in the file as in memory.
//!
//! - `__TEXT`, can be read and run: the header with the load commands; the code of the program; code that is made here,
//!   see `Routines`, and behind it the table for the unwinder; code of C libraries; constants without pointers.
//! - `__DATA`, can be written: a pointer for each import; what `rt_report` remembers; the pointer to the personality
//!   fn; data of C libraries; what each thread gets a copy of; all other data. Behind that, only in memory, large
//!   zeros.
//! - `__DWARF`, only with `-g`: the lines. Debuggers and the library look for them in the program, so it needs no
//!   `.dSYM` beside it.
//! - `__LINKEDIT`, for the loader: which pointers it has to fill in, the names of imports; the table of symbols; the
//!   signature.
use crate::memory::Stretch;
use crate::{cg::*, glob::*, lines, link::*, objs::ListKind, symbols, unwind::*, util::*};
use std::sync::atomic::Ordering::*;

mod code;
mod commands;
mod fixups;
mod needs;
mod signature;

use code::*;
use commands::*;
use fixups::Pointers;
use needs::Needs;
use signature::*;

const PAGE: usize = 0x4000;
/// Where the program is loaded, if the loader does not move it. Below that nothing is mapped, so that a pointer cut
/// off to 32 bits is never one.
const BASE: u64 = 0x1_0000_0000;

/// Room for the header in front of the code. `Code` keeps it free in front of its buffer, for ELF too, so that the
/// image can be built around the code, see `Site`.
pub const HEADER_ROOM: usize = 0x400;

/// Size of a descriptor of a thread static.
const DESCRIPTOR: usize = 24;
/// Size of an entry in the table of symbols.
const SYMBOL: usize = 16;

/// Lays out, relocates, hashes and returns the finished image. First it is found out what the program needs from
/// elsewhere, for the number of imports decides where everything is. Then the tables are made that say where things
/// are, and at last all is written into the image, the code by several threads.
pub fn link<C: Gen>(g: &G, cgs: &[C], fnpos: &VArr<FnPlace, FnId>, o: Order, threads: usize) -> Stretch {
    let unwind_tables = (o.unwinds || o.walks).then(|| Tables::new(cgs, &o.batches, !o.unwinds));
    // It has an entry more for each part of the code that is made here, and one for the end.
    let unwind_room = unwind_tables.as_ref().map(|t| t.room(5));
    let p = Program::new(g, cgs, fnpos, o, unwind_room, threads);
    let pointers = Pointers::new(&p);
    let behind = Behind::new(&p, pointers.fixups.len());

    let site = Site::new(cgs, &p.at.batches, &p.at.bases, behind.end, threads);
    let img = site.img;
    let (header, uuid_at) = p.header(&behind, pointers.fixups.len());
    img.put(0, &header);
    p.write_routines(img);
    if let Some(tables) = unwind_tables {
        p.write_unwind_info(img, tables);
    }
    p.write_objects(img);
    pointers.write_numbers(img);
    p.write_c_objects(img);
    pointers.write_slots(img);
    img.put(behind.fixups_at, &pointers.fixups);
    p.write_code(&site);
    behind.write(&p, img);
    // Last, as it hashes all of this.
    sign(img, behind.signature_at, p.at.data, uuid_at, threads);
    img
}

/// A program of which it is known what is in it and where that is.
struct Program<'a, C> {
    g: &'a G,
    cgs: &'a [C],
    fnpos: &'a VArr<FnPlace, FnId>,
    threads: usize,
    /// See `Order`.
    tries: bool,
    core_panics: bool,
    unwinds: bool,
    needs: Needs<'a>,
    at: Place,
    routines: Routines,
    /// How much there is for the table for the unwinder, if it has one.
    unwind_room: Option<usize>,
    /// For the header, whose room depends on them: the commands that name libraries, and how many sections the data has
    /// besides the one that is always there.
    lib_commands: Commands,
    more_sections: usize,
    header_room: usize,
    /// In the data, behind the pointers to the imports: what `rt_report` remembers, the pointer to the personality fn.
    state_at: usize,
    personality_at: usize,
}

impl<'a, C: Gen> Program<'a, C> {
    fn new(
        g: &'a G,
        cgs: &'a [C],
        fnpos: &'a VArr<FnPlace, FnId>,
        mut o: Order,
        unwind_room: Option<usize>,
        threads: usize,
    ) -> Self {
        let code_objects = std::mem::take(&mut o.code_objects);
        let mut needs = Needs::find(g, cgs, fnpos, &mut o, &code_objects);
        let (tries, core_panics, unwinds) = (o.tries, o.core_panics, o.unwinds);
        let imports = needs.names.len();

        let mut lib_commands = Commands::default();
        for l in &needs.libs {
            lib_commands.load_library(l);
        }
        for r in &g.orders.link.rpath {
            lib_commands.add_text(lc::RPATH, &[12], r);
        }
        let more_sections = more_sections(&needs);
        // Without libraries there is room for all in front of the code where that is made.
        let more_room = if more_sections != 0 && (needs.c_objects.data != 0 || g.debug) {
            SECTION as usize * (more_sections + 1)
        } else {
            0
        };
        let header_room = align_up(HEADER_ROOM + lib_commands.bytes.0.len() + more_room, HEADER_ROOM);

        // 8 bytes are enough for what is there if nothing says why the program ends.
        let report_size = needs.panics.as_ref().map_or(8, |p| p.size(REPORT_CODE)).next_multiple_of(16);
        // What the unwinder reads comes behind the wrappers.
        let routines_size = imports * STUB
            + report_size
            + match unwind_room {
                Some(room) => (WRAPPERS + room).next_multiple_of(16),
                None if tries || core_panics => WRAPPERS,
                None => 0,
            };
        // Counted from the start of the data.
        let state_at = imports * 8;
        let personality_at = state_at + needs.panics.is_some() as usize * 8;
        let pointers_end = personality_at + unwinds as usize * 8;

        let c_objects = &mut needs.c_objects;
        let room_for_c = if c_objects.text == 0 {
            0
        } else {
            c_objects.align + c_objects.text
        };
        let mut at = place(
            g,
            o,
            &code_objects,
            fnpos,
            Shape {
                numbers: &needs.numbers,
                header: header_room,
                stub: STUB,
                extra: routines_size + room_for_c,
                data_head: align_up(pointers_end, c_objects.align) + c_objects.data,
                page: PAGE,
                descriptor: DESCRIPTOR,
                thread_statics: std::mem::take(&mut needs.thread_statics),
                thread_of_c: (c_objects.thread_size, c_objects.thread_align),
            },
        );
        // The loader moves a program by any number of pages.
        if at.align > PAGE {
            crate::fail::unsupported(0, "unsupported: a static with an alignment of more than a page");
        }
        if c_objects.align > PAGE {
            crate::fail::unsupported(0, "unsupported: section of a C library with an alignment of more than a page");
        }
        // `bl` reaches 128 MB.
        if at.data > 120 << 20 {
            fail(0, "program too large for direct branches");
        }
        let report = at.extra + imports * STUB;
        let wrappers = report + report_size;
        let routines = Routines { stubs: at.extra, report, wrappers, unwind_info: wrappers + WRAPPERS };
        c_objects.text_at = align_up(at.extra + routines_size, c_objects.align);
        c_objects.data_at = at.data + align_up(pointers_end, c_objects.align);
        if let Some(panics) = &mut needs.panics {
            panics.table.place(&at.bases, routines.report + REPORT_CODE);
        }
        for &(object, import) in &needs.statics {
            at.object_at[object] = ObjectAt::in_image(pointer_at(&at, import));
        }

        let data = at.data;
        Program {
            g,
            cgs,
            fnpos,
            threads,
            tries,
            core_panics,
            unwinds,
            needs,
            at,
            routines,
            unwind_room,
            lib_commands,
            more_sections,
            header_room,
            state_at: data + state_at,
            personality_at: data + personality_at,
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

    fn stub_of(&self, import: usize) -> usize {
        self.routines.stubs + import * STUB
    }

    /// The header of the file with the load commands, and where the UUID is, which `sign` fills in.
    fn header(&self, behind: &Behind, fixups_size: usize) -> (Vec<u8>, usize) {
        let mut commands = Commands::default();
        self.add_segments(&mut commands, behind);
        commands
            .add(lc::DYLD_CHAINED_FIXUPS, 16)
            .u32s(&[behind.fixups_at as u32, fixups_size as u32]);
        commands.add_text(lc::LOAD_DYLINKER, &[12], "/usr/lib/dyld");
        let main = commands.add(lc::MAIN, 24);
        main.u64(if self.unwinds {
            self.routines.wrappers
        } else {
            self.main()
        } as u64);
        main.u64(self.g.orders.link.stack.unwrap_or(0).next_multiple_of(PAGE as u64));
        commands.load_library("/usr/lib/libSystem.B.dylib");
        commands.bytes.0.extend(&self.lib_commands.bytes.0);
        commands.count += self.lib_commands.count;
        // Behind the header of 32 bytes and the numbers of this command.
        let uuid_at = 32 + commands.bytes.0.len() + 8;
        commands.add(lc::UUID, 24).u32s(&[0; 4]);
        // For macOS, from version 11.0 on, made for that too, by no tool that is to be told.
        commands.add(lc::BUILD_VERSION, 24).u32s(&[1, 11 << 16, 11 << 16, 0]);
        let signature = [behind.signature_at as u32, (behind.end - behind.signature_at) as u32];
        commands.add(lc::CODE_SIGNATURE, 16).u32s(&signature);
        if let Some(s) = behind.symbols.as_ref().filter(|s| s.n != 0) {
            let table = [behind.symbols_at, s.n, behind.symbol_names_at, s.text].map(|x| x as u32);
            commands.add(lc::SYMTAB, 24).u32s(&table);
        }

        // 64 bits, arm64, a program; for the linker of the system (position-independent, names with their library,
        // nothing undefined), and MH_HAS_TLV_DESCRIPTORS.
        let flags = 0x0020_0085 | if self.at.thread.size != 0 { 1 << 23 } else { 0 };
        let mut header = Bytes::default();
        header.u32s(&[0xfeed_facf, 0x0100_000c, 0, 2, commands.count, commands.bytes.0.len() as u32, flags, 0]);
        header.0.extend(&commands.bytes.0);
        assert!(header.0.len() <= self.header_room);
        (header.0, uuid_at)
    }

    fn add_segments(&self, commands: &mut Commands, behind: &Behind) {
        let at = &self.at;
        commands.segment("__PAGEZERO", Extent { at: 0, size: BASE }, file(0, 0), 0, 0);
        let sections = 2 + self.unwind_room.is_some() as u32;
        commands.segment("__TEXT", memory(0, at.data), file(0, at.data), READ_RUN, sections);
        // Sections may not overlap: with tables this one ends in front of them, though code of C libraries comes
        // behind.
        let code_end = if self.unwind_room.is_some() {
            self.routines.unwind_info
        } else {
            at.constants
        };
        let code = memory(self.header_room, code_end - self.header_room);
        commands.section("__text", "__TEXT", code, self.header_room, 2, section::CODE);
        let constants = memory(at.constants, at.constants_end - at.constants);
        commands.section("__const", "__TEXT", constants, at.constants, 0, section::REGULAR);
        if let Some(room) = self.unwind_room {
            let from = self.routines.unwind_info;
            commands.section("__unwind_info", "__TEXT", memory(from, room), from, 2, section::REGULAR);
        }
        self.add_data_segment(commands);

        // In memory the zeros are in between.
        let moved = at.memory_end - at.file_end;
        if let Some(l) = &behind.lines {
            let size = behind.fixups_at - at.file_end;
            commands.segment("__DWARF", memory(at.file_end + moved, size), file(at.file_end, size), READ, 3);
            let mut from = at.file_end;
            for (name, size) in lines::SECTIONS.iter().zip(l.sizes()) {
                let extent = memory(from + moved, size);
                commands.section(&format!("__{name}"), "__DWARF", extent, from, 0, section::DEBUG);
                from += size;
            }
        }
        let size = behind.end - behind.fixups_at;
        let linkedit = memory(behind.fixups_at + moved, align_up(size, PAGE));
        commands.segment("__LINKEDIT", linkedit, file(behind.fixups_at, size), READ, 0);
    }

    fn add_data_segment(&self, commands: &mut Commands) {
        let (at, thread, c_objects) = (&self.at, &self.at.thread, &self.needs.c_objects);
        let has_c_data = c_objects.data != 0;
        commands.segment(
            "__DATA",
            memory(at.data, at.memory_end - at.data),
            file(at.data, at.file_end - at.data),
            READ_WRITE,
            1 + self.more_sections as u32 + (self.more_sections != 0 && has_c_data) as u32,
        );
        let of_c = |kind: ListKind| {
            let span = c_objects.list(kind);
            (c_objects.data_at + span.at, span.size)
        };
        let descriptors = (thread.descriptors, thread.objects.len() * DESCRIPTOR);
        let lists = [
            ("__mod_init_func", of_c(ListKind::AtStart), 3, section::INIT_FUNCS),
            ("__thread_vars", of_c(ListKind::Descriptors), 3, section::THREAD_VARS),
            ("__thread_data", (thread.at, thread.size), thread.align.max(1).ilog2(), section::THREAD_DATA),
            ("__thread_vars", descriptors, 3, section::THREAD_VARS),
        ];
        let mut done = at.data;
        for (name, (from, size), align, kind) in lists.into_iter().filter(|x| x.1 .1 != 0) {
            // Without data of C libraries only pointers are in front, and there is no room for a section more.
            if done == at.data && has_c_data {
                commands.section("__data", "__DATA", memory(done, from - done), done, 3, section::REGULAR);
            }
            commands.section(name, "__DATA", memory(from, size), from, align, kind);
            done = from + size;
        }
        let rest = if done == at.data { "__data" } else { "__rest" };
        commands.section(rest, "__DATA", memory(done, at.data_end - done), done, 3, section::REGULAR);
    }

    /// The code that is made here.
    fn write_routines(&self, img: Stretch) {
        let (needs, routines) = (&self.needs, &self.routines);
        let put_code = |asm: Asm| {
            for (i, x) in asm.code.iter().enumerate() {
                img.put(asm.at + i * 4, &x.to_le_bytes());
            }
        };
        for i in 0..needs.names.len() {
            let mut stub = Asm::new(self.stub_of(i));
            stub.load(16, self.pointer_to(i));
            stub.op(0xd61f_0200); // br x16
            put_code(stub);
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
                abort: self.stub_of(q.abort),
            };
            put_code(report_code(routines.report, false, &report));
            put_code(report_code(routines.report + REPORT_CODE / 2, true, &report));
        } else {
            let mut asm = Asm::new(routines.report);
            if self.core_panics {
                asm.jump(self.unwinding(part::START));
            } else {
                end_program(&mut asm, self.stub_of(needs.end));
            }
            put_code(asm);
        }
        if self.tries {
            put_code(attempt(routines.wrappers + TRY));
        }
        if self.unwinds {
            put_code(around_main(routines.wrappers, self.main(), self.unwinding(part::MAIN)));
        }
    }

    fn write_unwind_info(&self, img: Stretch, tables: Tables) {
        let at = self.routines.unwind_info;
        let addresses = self.addresses();
        let table = tables
            .place(&self.at.bases, &self.routines.frames(self.unwinds), self.at.data as u32)
            .compact(at, self.personality_at as u32, &|t| addresses.of(t));
        if self.unwind_room.is_none_or(|room| table.len() > room) {
            crate::fail::internal("tables for the unwinder");
        }
        img.put(at, &table);
    }

    fn write_objects(&self, img: Stretch) {
        let at = &self.at;
        for &i in &at.objects {
            // Large zeros are behind the end of the file.
            let place = at.object_at[i];
            if let Some(bytes) = at.thread.bytes(i, place).filter(|_| place.offset() < at.file_end) {
                img.put(bytes, &self.g.ob(i).bytes);
            }
        }
    }

    fn write_c_objects(&self, img: Stretch) {
        self.needs
            .c_objects
            .put(img, &|f| self.own_address(f), &|i| self.stub_of(i) as i64, &|i| self.pointer_to(i) as i64);
    }

    /// Each batch is copied to its place, then what it refers to is filled in.
    fn write_code(&self, site: &Site) {
        let (img, bases, routines) = (site.img, &self.at.bases[..], &self.routines);
        let addresses = self.addresses();
        each_batch(self.threads, bases, |i| {
            let b = &self.at.batches[i];
            site.copy(self.cgs, b, i, bases[i]);
            for r in b.relocs(self.cgs) {
                let offset = (r.at - b.start) as usize;
                let at = bases[i] + offset;
                // Whoever takes an address has made two instructions for it, `adrp` and `add`.
                let or = |at: usize, bits: u32| img.put_word(at, img.word(at) | bits);
                let put_address = |to: usize| {
                    or(at, page(at, to as u64));
                    or(at + 4, low(to) << 10);
                };
                match r.refers_to() {
                    RelocTarget::Code(x) => or(at, jump(at, addresses.of(x))),
                    RelocTarget::Address(x) => put_address(addresses.of(x)),
                    RelocTarget::Object(x) => match self.at.object_at[x].number() {
                        None => put_address(self.at.object_at[x].offset()),
                        // `movz r, n` and a `nop`: it is a power of two, so all its bits are in one half.
                        Some(n) => {
                            let n = n as u32;
                            let high = (n >> 16 != 0) as u32;
                            img.put_word(at, 0xd280_0000 | img.word(at) & 31 | high << 21 | (n >> (16 * high)) << 5);
                            img.put_word(at + 4, 0xd503_201f);
                        }
                    },
                    RelocTarget::Routine(k) => {
                        let to = match k {
                            ROUTINE_PANIC => routines.report,
                            ROUTINE_LOCATE => routines.report + REPORT_CODE / 2,
                            _ => routines.wrappers + TRY,
                        };
                        or(at, jump(at, to));
                    }
                }
            }
        });
    }
}

/// The data begins with a pointer for each import.
fn pointer_at(at: &Place, import: usize) -> usize {
    at.data + import * 8
}

/// How many sections the data may have more: a list of fns, descriptors, what is copied and descriptors again.
fn more_sections(needs: &Needs) -> usize {
    let of_c = |kind: ListKind| needs.c_objects.list(kind).size;
    let copied = needs.thread_statics.len();
    [of_c(ListKind::AtStart), of_c(ListKind::Descriptors), of_c(ListKind::Threads) | copied, copied]
        .iter()
        .filter(|x| **x != 0)
        .count()
}

/// What is behind the data, and where: lines, tables for the loader, the table of symbols, the signature.
struct Behind {
    symbols: Option<symbols::Symbols>,
    /// At the end of the data in the file.
    lines: Option<lines::Tables>,
    fixups_at: usize,
    symbols_at: usize,
    symbol_names_at: usize,
    signature_at: usize,
    end: usize,
}

impl Behind {
    fn new<C: Gen>(p: &Program<C>, fixups_size: usize) -> Behind {
        let (g, r) = (p.g, &p.routines);
        let (batches, bases) = (&p.at.batches[..], &p.at.bases[..]);
        let symbols = g.symbols.then(|| {
            let made_here = [
                (0, "__mh_execute_header"),
                (r.stubs, "stubs"),
                (r.report, "panicked"),
                (r.wrappers, "start"),
                (r.wrappers + TRY, "__rust_try"),
                (r.unwind_info, ""),
            ];
            symbols::symbols(g, batches, bases, &p.at.batch_of, p.fnpos, &made_here, p.threads)
        });
        let lines = symbols
            .as_ref()
            .filter(|_| g.debug)
            .map(|s| lines::tables(g, p.cgs, batches, bases, s, BASE, false, p.threads));
        let fixups_at = align_up(p.at.file_end + lines.as_ref().map_or(0, |l| l.size()), PAGE);
        let fixups_end = fixups_at + fixups_size;
        let symbols_at = align_up(fixups_end, 8);
        let (count, text) = symbols.as_ref().map_or((0, 0), |s| (s.n, s.text));
        let symbol_names_at = symbols_at + count * SYMBOL;
        let signature_at = align_up(if count != 0 { symbol_names_at + text } else { fixups_end }, 16);
        Behind {
            symbols,
            lines,
            fixups_at,
            symbols_at,
            symbol_names_at,
            signature_at,
            end: signature_at + SIGNATURE_HEAD + signature_at.div_ceil(PAGE) * 32,
        }
    }

    /// All but the tables for the loader and the signature.
    fn write<C: Gen>(&self, p: &Program<C>, img: Stretch) {
        if let Some(l) = &self.lines {
            l.write(img, p.at.file_end, p.threads);
        }
        if let Some(s) = &self.symbols {
            s.write(img, self.symbols_at, self.symbol_names_at, p.threads, |x, name| {
                // A local symbol in the first section: the name, what it is, the section, two bytes 0, the address.
                let mut e = [0u8; SYMBOL];
                e[..4].copy_from_slice(&name.to_le_bytes());
                (e[4], e[5]) = (0xe, 1);
                e[8..].copy_from_slice(&(BASE + x.at as u64).to_le_bytes());
                e
            });
        }
    }
}
