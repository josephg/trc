//! Where objects are in memory.
use super::format::PAGE;
use crate::{glob::*, link::*, memory::Stretch, wasm::Wasm};

/// Statics that only the linker can give a value, as it says something about memory. No other one can come from
/// outside.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum End {
    Data,
    HeapStart,
    /// Of the memory that the module begins with.
    Heap,
}

impl End {
    pub fn named(name: &str) -> Option<End> {
        match name {
            "__data_end" => Some(End::Data),
            "__heap_base" => Some(End::HeapStart),
            "__heap_end" => Some(End::Heap),
            _ => None,
        }
    }
}

/// Where objects are in memory.
pub(super) struct Memory {
    /// The address of each object; for one that stands for a fn its table slot.
    pub object_at: Vec<u32>,
    /// Data begins where the stack does, as that grows down.
    pub stack: usize,
    pub data_end: usize,
    /// Behind the zeros, which are not in the file.
    pub heap: usize,
    ends: Vec<(usize, End)>,
}

impl Memory {
    /// Places all that has no address yet: the statics and constants of the source, and `literals`. `ends` are the
    /// objects with an address in them that is known only at the end, and have no bytes.
    pub fn place(g: &G, mut object_at: Vec<u32>, stack: usize, ends: Vec<(usize, End)>, literals: &[usize]) -> Memory {
        let (start, made) = (g.base.objs as usize, g.nstr1.peek() as usize);
        let all = || (start..made).chain(literals.iter().copied());
        let mut at = stack;
        for x in &ends {
            object_at[x.0] = at as u32;
            at += 4;
        }
        // Not to be placed: they get the address of the first.
        let same = equal_constants(g, all());
        for x in &same {
            object_at[x.0] = 1;
        }
        let mut zeros = vec![];
        for i in all() {
            let o = g.ob(i);
            if object_at[i] != 0 {
                continue;
            }
            if o.nowhere() {
                object_at[i] = o.align;
                continue;
            }
            if (i < made || o.var) && is_large_zero(o) {
                zeros.push(i);
                continue;
            }
            at = align_up(at, o.align.max(1) as usize);
            object_at[i] = at as u32;
            at += o.bytes.len();
        }
        let data_end = at;
        for i in zeros {
            at = align_up(at, g.ob(i).align.max(16) as usize);
            object_at[i] = at as u32;
            at += g.ob(i).bytes.len();
        }
        for (i, first) in same {
            object_at[i] = object_at[first];
        }
        let heap = align_up(at, 16);
        if heap > 0x7fff_0000 {
            fail(0, "program too large");
        }
        Memory { object_at, stack, data_end, heap, ends }
    }

    /// So many bytes of it are in the module.
    pub fn data_len(&self) -> usize {
        self.data_end - self.stack
    }

    /// Writes the objects into the module, whose data begins at `data`.
    pub fn write(&self, g: &G, img: Stretch, data: usize) {
        let in_module = |address: usize| data + address - self.stack;
        for (i, address) in self.data() {
            let object = g.ob(i);
            let p = in_module(address);
            img.put(p, &object.bytes);
            for &(at, to, add) in &object.relocs {
                img.put(p + at as usize, &self.object_at[to as usize].wrapping_add(add).to_le_bytes());
            }
        }
        for &(object, end) in &self.ends {
            img.put(in_module(self.object_at[object] as usize), &(self.end(end) as u32).to_le_bytes());
        }
    }

    pub fn end(&self, end: End) -> usize {
        match end {
            End::Data => self.data_end,
            End::HeapStart => self.heap,
            End::Heap => self.heap.next_multiple_of(PAGE),
        }
    }

    /// The objects with bytes in the module.
    fn data(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        // Not all of `g.objs`: the names of instances with constants in them, `f::<{ S { a: 1 } }>`, may have made more
        // since.
        let l = self.object_at.iter().map(|x| *x as usize).enumerate();
        l.filter(|x| (self.stack..self.data_end).contains(&x.1))
    }
}

/// The objects that stand for statics of `extern` blocks.
pub(super) fn linker_statics(g: &G, cgs: &[Wasm], o: &Order) -> Vec<(usize, End)> {
    let mut names = vec![];
    let l = extern_statics(g, cgs, o, &mut names);
    let end = |(object, name): (usize, usize)| {
        let end = End::named(names[name]).unwrap_or_else(|| {
            let cells = g.cells.lock().unwrap();
            let c = cells.iter().find(|c| c.0 as usize == object).unwrap().1;
            fail(
                g.consts[c].tok - 1,
                format!("undefined symbol `{}`: a wasm module cannot import a static", names[name]),
            )
        });
        (object, end)
    };
    l.into_iter().map(end).collect()
}
