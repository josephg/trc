//! The numbers of the format, with the names that <elf.h> has for them.

pub(super) const ET_DYN: u16 = 3;
pub(super) const EM_X86_64: u16 = 62;
pub(super) const HEADER: usize = 64;

/// What a program header is about. The loader maps `LOAD`, and is told by the others where in there something is.
pub(super) mod pt {
    pub const LOAD: u32 = 1;
    pub const DYNAMIC: u32 = 2;
    pub const INTERP: u32 = 3;
    pub const NOTE: u32 = 4;
    pub const PHDR: u32 = 6;
    pub const TLS: u32 = 7;
    pub const GNU_EH_FRAME: u32 = 0x6474_e550;
    pub const GNU_STACK: u32 = 0x6474_e551;

    /// Flags.
    pub const X: u32 = 1;
    pub const W: u32 = 2;
    pub const R: u32 = 4;
}

pub(super) struct ProgramHeader {
    pub kind: u32,
    pub flags: u32,
    pub offset: usize,
    pub address: usize,
    pub file_size: usize,
    pub size: usize,
    pub align: usize,
}

pub(super) const PROGRAM_HEADER: usize = 56;

impl ProgramHeader {
    /// Of something that is in the file as it is in memory.
    pub fn new(kind: u32, flags: u32, offset: usize, address: usize, size: usize, align: usize) -> Self {
        ProgramHeader { kind, flags, offset, address, file_size: size, size, align }
    }

    pub fn write(&self, out: &mut Vec<u8>) {
        out.extend(self.kind.to_le_bytes());
        out.extend(self.flags.to_le_bytes());
        // The address is there twice: the second is a physical one, which only means something to firmware.
        for x in [self.offset, self.address, self.address, self.file_size, self.size, self.align] {
            out.extend((x as u64).to_le_bytes());
        }
    }
}

pub(super) mod sh {
    pub const PROGBITS: u32 = 1;
    pub const SYMTAB: u32 = 2;
    pub const STRTAB: u32 = 3;
    pub const RELA: u32 = 4;
    pub const HASH: u32 = 5;
    pub const DYNAMIC: u32 = 6;
    pub const NOTE: u32 = 7;
    pub const NOBITS: u32 = 8;
    pub const DYNSYM: u32 = 11;
    pub const GNU_VERNEED: u32 = 0x6fff_fffe;
    pub const GNU_VERSYM: u32 = 0x6fff_ffff;

    /// Flags.
    pub const WRITE: u64 = 1;
    pub const ALLOC: u64 = 2;
    pub const EXEC: u64 = 4;
    pub const MERGE: u64 = 0x10;
    pub const STRINGS: u64 = 0x20;
    pub const THREAD: u64 = 0x400;
}

#[derive(Default)]
pub(super) struct SectionHeader {
    /// Where the name is among those of the sections.
    pub name: u32,
    pub kind: u32,
    pub flags: u64,
    pub address: usize,
    pub offset: usize,
    pub size: usize,
    /// The number of another section that this one refers to, and one more number whose meaning depends on the kind.
    pub link: u32,
    pub info: u32,
    pub align: usize,
    pub entry_size: usize,
}

pub(super) const SECTION_HEADER: usize = 64;

impl SectionHeader {
    pub fn words(&self) -> [u64; SECTION_HEADER / 8] {
        [
            self.name as u64 | (self.kind as u64) << 32,
            self.flags,
            self.address as u64,
            self.offset as u64,
            self.size as u64,
            self.link as u64 | (self.info as u64) << 32,
            self.align as u64,
            self.entry_size as u64,
        ]
    }
}

/// What the entries of the table `.dynamic` say.
pub(super) mod dt {
    pub const NULL: u64 = 0;
    pub const NEEDED: u64 = 1;
    pub const HASH: u64 = 4;
    pub const STRTAB: u64 = 5;
    pub const SYMTAB: u64 = 6;
    pub const RELA: u64 = 7;
    pub const RELASZ: u64 = 8;
    pub const RELAENT: u64 = 9;
    pub const STRSZ: u64 = 10;
    pub const SYMENT: u64 = 11;
    pub const SONAME: u64 = 14;
    pub const INIT_ARRAY: u64 = 25;
    pub const FINI_ARRAY: u64 = 26;
    pub const INIT_ARRAYSZ: u64 = 27;
    pub const FINI_ARRAYSZ: u64 = 28;
    pub const RUNPATH: u64 = 29;
    pub const PREINIT_ARRAY: u64 = 32;
    pub const PREINIT_ARRAYSZ: u64 = 33;
    pub const VERSYM: u64 = 0x6fff_fff0;
    pub const FLAGS_1: u64 = 0x6fff_fffb;
    pub const VERNEED: u64 = 0x6fff_fffe;
    pub const VERNEEDNUM: u64 = 0x6fff_ffff;

    /// A flag of `FLAGS_1`: the file is a program, although it can be anywhere in memory like a library.
    pub const PIE: u64 = 0x0800_0000;
}

/// What the loader does for a pointer: `[address, what, number]`. `R_NONE` leaves it 0.
pub(super) type Relocation = [u64; 3];
pub(super) const R_NONE: u64 = 0;
/// The address of a symbol, whose number is in the upper half, and the number are added.
pub(super) const R_64: u64 = 1;

/// The address of a symbol; the number is not looked at.
pub(super) const R_GLOB_DAT: u64 = 6;
/// The number is an address in the file; where the file is in memory is added.
pub(super) const R_RELATIVE: u64 = 8;

/// The entry for import `i` in `.dynsym`, which begins with an empty one.
pub(super) fn symbol(i: usize) -> u64 {
    (i as u64 + 1) << 32
}

pub(super) const SYMBOL: usize = 24;

/// The hash of a name that ELF prescribes, here for those of versions.
pub(super) fn hash(s: &str) -> u32 {
    let mut h = 0u32;
    for c in s.bytes() {
        h = (h << 4).wrapping_add(c as u32);
        let g = h & 0xf000_0000;
        h = (h ^ g >> 24) & !g;
    }
    h
}
