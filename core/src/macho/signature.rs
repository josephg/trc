//! The ad-hoc signature, without which the system runs no program.
use super::PAGE;
use crate::{memory::Stretch, par::par, sha::sha256};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// The name of the program in its signature.
const IDENTIFIER: &[u8] = b"mini\0";
/// What is in front of the hashes, one of 32 bytes for each page: the header of the signature with an index of one
/// entry, the code directory, the name.
pub(super) const SIGNATURE_HEAD: usize = 20 + CODE_DIRECTORY + IDENTIFIER.len();
const CODE_DIRECTORY: usize = 88;

/// Signs the image, whose signature is to be at `at`: hashes all pages in front of that. The system only runs signed
/// programs; this signature says nothing about who made it. `text_size`: of the segment with the code; `uuid`: where
/// that is, which has to be in the first page.
pub(super) fn sign(img: Stretch, at: usize, text_size: usize, uuid: usize, threads: usize) {
    let pages = at.div_ceil(PAGE);
    let hashes = at + SIGNATURE_HEAD;
    let size = SIGNATURE_HEAD + pages * 32;
    let mut bytes: Vec<u8> = vec![];
    // Unlike all else it is big-endian.
    let mut words = |l: &[u32]| bytes.extend(l.iter().flat_map(|v| v.to_be_bytes()));
    // The header: a signature with one entry, a code directory (kind 0) at 20.
    words(&[0xfade_0cc0, size as u32, 1, 0, 20]);
    // The code directory: its size, version, flags (ad-hoc, made by a linker).
    words(&[0xfade_0c02, (size - 20) as u32, 0x20400, 0x20002]);
    // Where the hashes and the name are, how many hashes of other things and of pages there are, how much is signed.
    words(&[(CODE_DIRECTORY + IDENTIFIER.len()) as u32, CODE_DIRECTORY as u32, 0, pages as u32, at as u32]);
    // The hashes have 32 bytes, SHA-256, of pages of 2^14 bytes.
    words(&[0x2002_000e]);
    // Four fields that are not used, and how much is signed in 64 bits, if that is more than 32 bits.
    words(&[0, 0, 0, 0, 0, 0]);
    // In 64 bits each: the beginning and size of the segment with the code, and that it is that of a program.
    words(&[0, 0, 0, text_size as u32, 0, 1]);
    bytes.extend(IDENTIFIER);
    debug_assert_eq!(bytes.len(), SIGNATURE_HEAD);
    let put = |at: usize, b: &[u8]| img.put(at, b);
    put(at, &bytes);

    // Two pages at a time where that is possible: a CPU can work on both together. Says whether it did two.
    let page = |i: usize| img.part(i * PAGE, PAGE.min(at - i * PAGE));
    let hash = |i: usize| {
        if i + 1 < pages && page(i + 1).len() == PAGE {
            put(hashes + i * 32, sha256([page(i), page(i + 1)]).as_flattened());
            return true;
        }
        put(hashes + i * 32, &sha256([page(i)])[0]);
        false
    };
    let next = AtomicUsize::new(0);
    par(if pages < 16 { 1 } else { threads }, |_| loop {
        let i = next.fetch_add(2, Relaxed);
        if i >= pages {
            break;
        }
        if !hash(i) && i + 1 < pages {
            hash(i + 1);
        }
    });

    // The UUID is derived from the hashes of the pages, so it is the same for the same program. It is in the first
    // page, which is hashed again.
    let all = img.part(hashes, pages * 32);
    put(uuid, &sha256([all])[0][..16]);
    put(hashes, &sha256([page(0)])[0]);
}
