//! What is behind all that is loaded, for people and tools: the names of the fns, the table of them, what `-g` adds,
//! and the sections, which say where all is.
use super::{format::*, system::NOTE, tables::*, Program};
use crate::memory::Stretch;
use crate::{cg::Gen, link::*, symbols::Symbols};

/// `.dynsym` and `.dynstr`, by their numbers in `LOADED`, where other sections refer to them.
const DYNSYM: u32 = 8;
const DYNSTR: u32 = 9;

/// The names of the sections, each with a 0 behind it. Every part that is loaded has a section: `strip` leaves out what
/// has none.
const LOADED: &[u8] = b"\0.text\0.rodata\0.got\0.dynamic\0.data\0.bss\0.interp\0.dynsym\0.dynstr\
    \0.rela.dyn\0.gnu.version_r\0.gnu.version\0.note.tag\0.hash\0.eh_frame_hdr\0.eh_frame\
    \0.gcc_except_table\0.tdata\0.tbss\0.symtab\0.strtab\0.shstrtab\0";
const DEBUG: &[u8] = b".debug_abbrev\0.debug_info\0.debug_line\0.debug_str\0";

/// Where the parts are in the file, one behind the other.
pub(super) struct Names {
    symbols: Symbols,
    lines: Option<crate::lines::Tables>,
    /// How many sections are loaded, with the empty one at the start, and how many there are.
    loaded: usize,
    count: usize,
    symbols_at: usize,
    names_at: usize,
    /// The names of the sections, each with a 0 behind it.
    section_names: Vec<u8>,
    section_names_at: usize,
    pub headers_at: usize,
    pub end: usize,
}

impl Names {
    /// They come behind the first `from` bytes of the file.
    pub fn new<C: Gen>(p: &Program<C>, from: usize) -> Names {
        let g = p.g;
        let r = &p.routines;
        let made_here = [
            (r.stubs, "stubs"),
            (r.report, "panicked"),
            (r.start, "_start"),
            (r.wrappers, "start"),
            (r.wrappers + super::code::TRY, "__rust_try"),
            (r.end, ""),
        ];
        let (batches, bases) = (&p.at.batches[..], &p.at.bases[..]);
        let symbols = crate::symbols::symbols(g, batches, bases, &p.at.batch_of, p.fnpos, &made_here, p.threads);
        crate::subt(" symbols");
        let lines = g
            .debug
            .then(|| crate::lines::tables(g, p.cgs, batches, bases, &symbols, 0, true, p.threads));
        crate::subt(" lines");

        let has_thread = p.at.thread.size != 0;
        let loaded = 13 + p.is_freebsd as usize * 2 + p.has_frames as usize * 3 + has_thread as usize * 3;
        let count = loaded + 3 + if lines.is_some() { 4 } else { 0 };
        let section_names = [LOADED, if lines.is_some() { DEBUG } else { &[] }].concat();
        let symbols_at = align_up(from, 8);
        // The table begins with an empty entry.
        let names_at = symbols_at + SYMBOL + symbols.n * SYMBOL;
        let section_names_at = names_at + symbols.text;
        let lines_size = lines.as_ref().map_or(0, |l| l.size());
        let headers_at = align_up(section_names_at + section_names.len() + lines_size, 8);
        Names {
            symbols,
            lines,
            loaded,
            count,
            symbols_at,
            names_at,
            section_names,
            section_names_at,
            headers_at,
            end: headers_at + count * SECTION_HEADER,
        }
    }

    /// For the header of the file: how many sections there are, and which one has their names.
    pub fn numbers(&self) -> (usize, usize) {
        (self.count, self.loaded + 2)
    }

    pub fn write<C: Gen>(&self, p: &Program<C>, tables: &Tables<C>, img: Stretch) {
        img.put(self.symbols_at, &[0; SYMBOL]);
        self.symbols
            .write(img, self.symbols_at + SYMBOL, self.names_at, p.threads, |x, name| {
                // A local fn in section 1, `.text`: the name, 2 for a fn, the section, address, size.
                let mut e = [0u8; SYMBOL];
                e[..4].copy_from_slice(&name.to_le_bytes());
                (e[4], e[6]) = (2, 1);
                e[8..16].copy_from_slice(&(x.at as u64).to_le_bytes());
                e[16..].copy_from_slice(&((x.end - x.at) as u64).to_le_bytes());
                e
            });
        crate::subt(" symbols copied");
        img.put(self.section_names_at, &self.section_names);
        if let Some(l) = &self.lines {
            l.write(img, self.lines_at(), p.threads);
        }

        let mut sections = self.of_program(p, tables);
        sections.extend(self.of_tables(tables));
        if p.at.thread.size != 0 {
            sections.extend(self.of_threads(p));
        }
        debug_assert_eq!(sections.len(), self.loaded);
        sections.extend(self.not_loaded_ones());
        debug_assert_eq!(sections.len(), self.count);
        for (i, x) in sections.iter().enumerate() {
            put_words(img, self.headers_at + i * SECTION_HEADER, &x.words());
        }
    }

    fn lines_at(&self) -> usize {
        self.section_names_at + self.section_names.len()
    }

    /// Where the name of a section is in the table of them.
    fn name(&self, n: &str) -> u32 {
        let n = n.as_bytes();
        let is_it = |x: &[u8]| x[..n.len()] == *n && x[n.len()] == 0;
        self.section_names.windows(n.len() + 1).position(is_it).unwrap() as u32
    }

    /// Of what is in the first two parts of the file: there an offset is an address, too.
    fn same(&self, n: &str, kind: u32, flags: u64, from: usize, to: usize, align: usize) -> SectionHeader {
        SectionHeader {
            name: self.name(n),
            kind,
            flags,
            address: from,
            offset: from,
            size: to - from,
            align,
            ..Default::default()
        }
    }

    fn not_loaded(&self, n: &str, kind: u32, offset: usize, size: usize, align: usize) -> SectionHeader {
        SectionHeader { name: self.name(n), kind, offset, size, align, ..Default::default() }
    }

    /// The first ones: of the program itself, in the order of `LOADED`, which `DYNSYM` and `DYNSTR` rely on.
    fn of_program<C: Gen>(&self, p: &Program<C>, tables: &Tables<C>) -> Vec<SectionHeader> {
        let at = &p.at;
        let data = sh::ALLOC | sh::WRITE;
        let data_end = if at.thread.size != 0 { at.thread.at } else { at.data_end };
        let interp = SectionHeader {
            address: tables.address,
            offset: tables.offset,
            ..self.same(".interp", sh::PROGBITS, sh::ALLOC, 0, p.os.interp.len(), 1)
        };
        vec![
            SectionHeader::default(),
            self.same(".text", sh::PROGBITS, sh::ALLOC | sh::EXEC, crate::macho::HEADER_ROOM, at.constants, 16),
            self.same(".rodata", sh::PROGBITS, sh::ALLOC, at.constants, at.constants_end, 1),
            SectionHeader {
                entry_size: 8,
                ..self.same(".got", sh::PROGBITS, data, p.pointer_to(0), p.dynamic_at, 8)
            },
            SectionHeader {
                link: DYNSTR,
                entry_size: 16,
                ..self.same(".dynamic", sh::DYNAMIC, data, p.dynamic_at, p.vars_at, 8)
            },
            self.same(".data", sh::PROGBITS, data, p.vars_at, data_end, 1),
            self.same(".bss", sh::NOBITS, data, at.data_end, at.memory_end, 1),
            interp,
        ]
    }

    /// What the loader and the unwinder read.
    fn of_tables<C: Gen>(&self, t: &Tables<C>) -> Vec<SectionHeader> {
        let table = |n: &str, kind: u32, from: usize, to: usize, align: usize| SectionHeader {
            address: t.address + from,
            offset: t.offset + from,
            ..self.same(n, kind, sh::ALLOC, from, to, align)
        };
        let mut sections = vec![
            // `info`: the first symbol that is not local.
            SectionHeader {
                link: DYNSTR,
                info: 1,
                entry_size: SYMBOL,
                ..table(".dynsym", sh::DYNSYM, t.symbols_at, t.strings_at, 8)
            },
            table(".dynstr", sh::STRTAB, t.strings_at, t.strings_at + t.strings.len(), 1),
            SectionHeader {
                link: DYNSYM,
                entry_size: size_of::<Relocation>(),
                ..table(".rela.dyn", sh::RELA, t.relocations_at, t.needs_at, 8)
            },
            SectionHeader {
                link: DYNSTR,
                info: t.files,
                ..table(".gnu.version_r", sh::GNU_VERNEED, t.needs_at, t.versions_at, 1)
            },
            SectionHeader {
                link: DYNSYM,
                entry_size: 2,
                ..table(".gnu.version", sh::GNU_VERSYM, t.versions_at, t.versions_at + t.versions_size, 2)
            },
        ];
        if let Some(note_at) = t.note_at {
            let hash_at = note_at + size_of_val(&NOTE);
            sections.push(table(".note.tag", sh::NOTE, note_at, hash_at, 4));
            sections.push(SectionHeader {
                link: DYNSYM,
                entry_size: 4,
                ..table(".hash", sh::HASH, hash_at, t.loader_end, 4)
            });
        }
        if let Some(Frames { tables, at }) = &t.frames {
            let (header, size) = tables.sizes();
            let rows_at = at + size - tables.rows();
            sections.push(table(".eh_frame_hdr", sh::PROGBITS, *at, at + header, 4));
            sections.push(table(".eh_frame", sh::PROGBITS, at + header, rows_at, 4));
            sections.push(table(".gcc_except_table", sh::PROGBITS, rows_at, at + size, 1));
        }
        sections
    }

    /// What each thread gets a copy of, and the data behind that.
    fn of_threads<C: Gen>(&self, p: &Program<C>) -> [SectionHeader; 3] {
        let thread = &p.at.thread;
        let data = sh::ALLOC | sh::WRITE;
        let flags = data | sh::THREAD;
        let end = thread.at + thread.file;
        [
            self.same(".tdata", sh::PROGBITS, flags, thread.at, end, thread.align),
            // The zeros of `.tbss` have an address, but no place there: what comes next has the same one.
            SectionHeader {
                size: thread.size - thread.file,
                ..self.same(".tbss", sh::NOBITS, flags, end, end, thread.align)
            },
            self.same(".data", sh::PROGBITS, data, end, p.at.data_end, 1),
        ]
    }

    fn not_loaded_ones(&self) -> Vec<SectionHeader> {
        let s = &self.symbols;
        let mut sections = vec![
            SectionHeader {
                link: self.loaded as u32 + 1,
                info: s.n as u32 + 1,
                entry_size: SYMBOL,
                ..self.not_loaded(".symtab", sh::SYMTAB, self.symbols_at, SYMBOL + s.n * SYMBOL, 8)
            },
            self.not_loaded(".strtab", sh::STRTAB, self.names_at, s.text, 1),
            self.not_loaded(".shstrtab", sh::STRTAB, self.section_names_at, self.section_names.len(), 1),
        ];
        if let Some(l) = &self.lines {
            // The names of fns are there once, for both tables. The flags are those that others have here.
            sections.push(SectionHeader {
                flags: sh::MERGE | sh::STRINGS,
                entry_size: 1,
                ..self.not_loaded(".debug_str", sh::PROGBITS, self.names_at, s.text, 1)
            });
            let mut from = self.lines_at();
            for (n, size) in crate::lines::SECTIONS.iter().zip(l.sizes()) {
                sections.push(self.not_loaded(&format!(".{n}"), sh::PROGBITS, from, size, 1));
                from += size;
            }
        }
        sections
    }
}
