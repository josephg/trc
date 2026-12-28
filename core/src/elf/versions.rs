//! The versions of names, by which glibc and the libraries of FreeBSD keep old programs running.
use super::{format::*, system::*};
use crate::link::number_in;

/// The libraries to load and the versions of names that the program asks them for.
pub(super) struct Versions<'a> {
    /// For each library its versions.
    pub files: Vec<(&'a str, Vec<&'a str>)>,
    /// For each import, as numbers in `files`. `None` lets the loader take what it finds first.
    pub of: Vec<Option<(usize, usize)>>,
}

impl<'a> Versions<'a> {
    /// `#[link_name = "name@VERSION"]` asks for a certain version, as with any linker, and `name@` is one that need not
    /// be there. Both lose what is behind the name. The imports `weak` need not be there either.
    pub fn new(os: &Os, names: &mut [&'a str], weak: &[usize]) -> Versions<'a> {
        let mut known: Vec<Option<(&str, &str)>> = names
            .iter_mut()
            .map(|n| match n.split_once('@') {
                None => version(os.libs, n),
                Some((name, "")) => {
                    *n = name;
                    None
                }
                Some((name, v)) => {
                    *n = name;
                    let file = version(os.libs, name).map_or(os.libc, |x| x.0);
                    Some((file, v.trim_start_matches('@')))
                }
            })
            .collect();
        // If a library lacks a version that is asked for, the program does not start. So nothing is said of these.
        for &i in weak {
            known[i] = None;
        }

        // In the order of the imports, but libc comes last, as linkers have it.
        let mut files: Vec<(&str, Vec<&str>)> = vec![];
        for libc in [false, true] {
            for (file, _) in known.iter().flatten() {
                if (*file == os.libc) == libc && files.iter().all(|x| x.0 != *file) {
                    files.push((file, vec![]));
                }
            }
        }
        let of = known
            .iter()
            .map(|k| {
                let (file, v) = (*k)?;
                let i = files.iter().position(|x| x.0 == file).unwrap();
                Some((i, number_in(&mut files[i].1, v)))
            })
            .collect();
        Versions { files, of }
    }

    /// `.gnu.version`, the number of a version for each symbol, and `.gnu.version_r`, which says for each file what
    /// they mean. `put` puts a name into the table of strings.
    pub fn tables(&self, dynamic: &mut Vec<[u64; 2]>, put: &mut dyn FnMut(&str) -> usize) -> (Vec<u8>, Vec<u8>) {
        // 0 is that of a symbol nobody else sees, 1 that of one without a version.
        let first: Vec<usize> = self
            .files
            .iter()
            .scan(2, |next, (_, versions)| {
                let first = *next;
                *next += versions.len();
                Some(first)
            })
            .collect();
        let mut numbers: Vec<u8> = vec![0, 0];
        for v in &self.of {
            numbers.extend((v.map_or(1, |(file, i)| first[file] + i) as u16).to_le_bytes());
        }

        // Both kinds of entries have 16 bytes, and end with the distance to the next one of their kind, or 0.
        let mut needs = vec![];
        for (i, (file, versions)) in self.files.iter().enumerate() {
            let is_last = i + 1 == self.files.len();
            let name = put(file);
            dynamic.push([dt::NEEDED, name as u64]);
            needs.extend(1u16.to_le_bytes());
            needs.extend((versions.len() as u16).to_le_bytes());
            for x in [name, 16, if is_last { 0 } else { 16 + versions.len() * 16 }] {
                needs.extend((x as u32).to_le_bytes());
            }
            for (j, v) in versions.iter().enumerate() {
                needs.extend(hash(v).to_le_bytes());
                needs.extend([0, 0]);
                needs.extend(((first[i] + j) as u16).to_le_bytes());
                for x in [put(v), if j + 1 < versions.len() { 16 } else { 0 }] {
                    needs.extend((x as u32).to_le_bytes());
                }
            }
        }
        (numbers, needs)
    }
}
