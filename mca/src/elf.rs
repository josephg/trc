//! Reads the code and the names of functions from an ELF file for x86-64.

use std::fmt;
use std::ops::Range;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub name: String,
    pub address: u64,
    pub file: Range<usize>,
    pub is_code: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Function {
    pub name: String,
    pub address: u64,
    pub size: u64,
}

pub struct Elf {
    bytes: Vec<u8>,
    pub sections: Vec<Section>,
    /// By address, one for each place.
    pub functions: Vec<Function>,
    /// All other symbols of code, such as labels.
    pub labels: Vec<Function>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    NotElf,
    /// Not little-endian x86-64.
    OtherMachine,
    CutOff,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Error::NotElf => "not an ELF file",
            Error::OtherMachine => "not for x86-64",
            Error::CutOff => "the file is cut off",
        })
    }
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn number(&self, at: usize, bytes: usize) -> Result<u64, Error> {
        let end = at.checked_add(bytes).ok_or(Error::CutOff)?;
        let part = self.0.get(at..end).ok_or(Error::CutOff)?;
        let mut whole = [0; 8];
        whole[..bytes].copy_from_slice(part);
        Ok(u64::from_le_bytes(whole))
    }

    fn text(&self, at: usize) -> String {
        let rest = self.0.get(at..).unwrap_or(&[]);
        let end = rest.iter().position(|x| *x == 0).unwrap_or(rest.len());
        String::from_utf8_lossy(&rest[..end]).into_owned()
    }
}

/// As the table of sections has it.
struct Header {
    name: usize,
    kind: u64,
    flags: u64,
    address: u64,
    offset: usize,
    size: usize,
    link: usize,
}

const NO_BITS: u64 = 8;
const SYMBOLS: [u64; 2] = [2, 11];
const EXECUTABLE: u64 = 4;
const MACHINE: u64 = 62;
const LOAD: u64 = 1;
const RUN: u64 = 1;
const FUNCTION: u8 = 2;
const NO_TYPE: u8 = 0;

/// What is loaded to be run, for programs without a table of sections.
fn code_segments(reader: &Reader) -> Result<Vec<Section>, Error> {
    let start = reader.number(32, 8)? as usize;
    let (size, count) = (reader.number(54, 2)? as usize, reader.number(56, 2)? as usize);
    let mut found = vec![];
    for at in (0..count).map(|n| start + n * size) {
        let (kind, flags) = (reader.number(at, 4)?, reader.number(at + 4, 4)?);
        let (offset, address) = (reader.number(at + 8, 8)? as usize, reader.number(at + 16, 8)?);
        let length = reader.number(at + 32, 8)? as usize;
        if kind == LOAD && flags & RUN != 0 {
            let file = offset..offset.saturating_add(length).min(reader.0.len());
            found.push(Section { name: "code".to_string(), address, file, is_code: true });
        }
    }
    Ok(found)
}

impl Elf {
    pub fn read(bytes: Vec<u8>) -> Result<Elf, Error> {
        let reader = Reader(&bytes);
        if !bytes.starts_with(b"\x7fELF") {
            return Err(Error::NotElf);
        }
        if bytes.get(4..6) != Some(&[2, 1]) || reader.number(18, 2)? != MACHINE {
            return Err(Error::OtherMachine);
        }
        let start = reader.number(40, 8)? as usize;
        let (size, count) = (reader.number(58, 2)? as usize, reader.number(60, 2)? as usize);
        let names = reader.number(62, 2)? as usize;
        let mut headers = vec![];
        for n in 0..count {
            let at = start + n * size;
            headers.push(Header {
                name: reader.number(at, 4)? as usize,
                kind: reader.number(at + 4, 4)?,
                flags: reader.number(at + 8, 8)?,
                address: reader.number(at + 16, 8)?,
                offset: reader.number(at + 24, 8)? as usize,
                size: reader.number(at + 32, 8)? as usize,
                link: reader.number(at + 40, 4)? as usize,
            });
        }
        let names = headers.get(names).map_or(0, |x| x.offset);
        let mut sections: Vec<Section> = headers
            .iter()
            .map(|x| Section {
                name: reader.text(names + x.name),
                address: x.address,
                file: if x.kind == NO_BITS {
                    0..0
                } else {
                    x.offset..x.offset.saturating_add(x.size).min(bytes.len())
                },
                is_code: x.flags & EXECUTABLE != 0,
            })
            .collect();
        if sections.is_empty() {
            sections = code_segments(&reader)?;
        }
        let (mut functions, mut labels) = (vec![], vec![]);
        for table in headers.iter().filter(|x| SYMBOLS.contains(&x.kind)) {
            let names = headers.get(table.link).ok_or(Error::CutOff)?.offset;
            for at in (table.offset..table.offset + table.size).step_by(24) {
                let kind = reader.number(at + 4, 1)? as u8 & 15;
                let section = reader.number(at + 6, 2)? as usize;
                let found = Function {
                    name: reader.text(names + reader.number(at, 4)? as usize),
                    address: reader.number(at + 8, 8)?,
                    size: reader.number(at + 16, 8)?,
                };
                if sections.get(section).is_some_and(|x| x.is_code) && !found.name.is_empty() {
                    match kind {
                        FUNCTION if found.size > 0 => functions.push(found),
                        FUNCTION | NO_TYPE => labels.push(found),
                        _ => {}
                    }
                }
            }
        }
        if functions.is_empty() {
            // Nobody left the names in it: each piece of code as a whole.
            functions.extend(sections.iter().filter(|x| x.is_code && !x.file.is_empty()).map(|x| Function {
                name: x.name.clone(),
                address: x.address,
                size: x.file.len() as u64,
            }));
        }
        functions.sort_by_key(|x| x.address);
        functions.dedup_by_key(|x| x.address);
        labels.sort_by_key(|x| x.address);
        Ok(Elf { sections, functions, labels, bytes })
    }

    /// The code at these addresses, as far as it is in one section.
    pub fn code(&self, range: Range<u64>) -> Option<&[u8]> {
        let holds = |x: &&Section| x.is_code && (x.address..x.address + x.file.len() as u64).contains(&range.start);
        let section = self.sections.iter().find(holds)?;
        let from = section.file.start + (range.start - section.address) as usize;
        let to = (from + (range.end - range.start) as usize).min(section.file.end);
        self.bytes.get(from..to)
    }

    pub fn section(&self, name: &str) -> Option<(&Section, &[u8])> {
        let section = self.sections.iter().find(|x| x.name == name)?;
        Some((section, self.bytes.get(section.file.clone())?))
    }
}
