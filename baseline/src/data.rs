//! Static data: strings, constants and statics.
use crate::ir::{Base, DataSection, Mem};
use crate::program::{ConstVal, Program};
use crate::types::*;
use crate::util::*;

pub struct Data {
    pub rodata: DataSection,
    pub data: DataSection,
    strs: Vec<Option<u32>>,
    consts: Vec<Option<u32>>,
    statics: Vec<Mem>,
}

/// Lays out all statics; string literals and aggregate constants are added when first used.
pub fn build(p: &mut Program) -> Data {
    let mut d = Data {
        rodata: DataSection::default(),
        data: DataSection::default(),
        strs: vec![None; p.strs.len()],
        consts: vec![None; p.consts.len()],
        statics: Vec::with_capacity(p.statics.len()),
    };
    for i in 0..p.statics.len() {
        let s = &p.statics[i];
        let (ty, v, mutable) = (s.ty.unwrap(), s.value.clone().unwrap(), s.ast.mutable);
        let mem = if !mutable {
            Mem { base: Base::Rodata, off: d.add(p, &v, ty, false) }
        } else if is_zero(&v) {
            // Offsets of zeroed statics are fixed up below, once the initialised part is complete.
            let l = p.layout(ty, 0).unwrap();
            let off = align_up(d.data.zeroed as u64, 16) as u32;
            d.data.zeroed = off + l.size as u32;
            Mem { base: Base::Data, off: ZEROED | off }
        } else {
            Mem { base: Base::Data, off: d.add(p, &v, ty, true) }
        };
        d.statics.push(mem);
    }
    let len = align_up(d.data.bytes.len() as u64, 16) as usize;
    d.data.bytes.resize(len, 0);
    for m in &mut d.statics {
        if m.off & ZEROED != 0 {
            m.off = (m.off & !ZEROED) + len as u32;
        }
    }
    d
}
const ZEROED: u32 = 1 << 31;

fn is_zero(v: &ConstVal) -> bool {
    match v {
        ConstVal::Int(v) => *v == 0,
        ConstVal::Agg(vs) => vs.iter().all(is_zero),
        ConstVal::Repeat(v, _) => is_zero(v),
        _ => false,
    }
}
fn reserve(s: &mut DataSection, size: u64, align: u64) -> u32 {
    let off = align_up(s.bytes.len() as u64, align);
    s.bytes.resize((off + size) as usize, 0);
    off as u32
}

impl Data {
    /// The rodata offset of a string literal.
    pub fn string(&mut self, p: &Program, s: u32) -> u32 {
        if let Some(off) = self.strs[s as usize] {
            return off;
        }
        let off = self.rodata.bytes.len() as u32;
        self.rodata.bytes.extend_from_slice(&p.strs[s as usize]);
        self.strs[s as usize] = Some(off);
        off
    }
    pub fn static_mem(&self, id: u32) -> Mem {
        self.statics[id as usize]
    }
    /// The rodata copy of an aggregate constant.
    pub fn constant(&mut self, p: &mut Program, id: u32) -> Mem {
        let off = match self.consts[id as usize] {
            Some(off) => off,
            None => {
                let c = &p.consts[id as usize];
                let (v, ty) = (c.value.clone().unwrap(), c.ty.unwrap());
                let off = self.add(p, &v, ty, false);
                self.consts[id as usize] = Some(off);
                off
            }
        };
        Mem { base: Base::Rodata, off }
    }
    fn add(&mut self, p: &mut Program, v: &ConstVal, ty: Ty, mutable: bool) -> u32 {
        let l = p.layout(ty, 0).unwrap();
        let section = if mutable { &mut self.data } else { &mut self.rodata };
        let off = reserve(section, l.size, l.align);
        self.write(p, v, ty, mutable, off);
        off
    }
    fn write(&mut self, p: &mut Program, v: &ConstVal, ty: Ty, mutable: bool, off: u32) {
        let l = p.layout(ty, 0).unwrap();
        match v {
            ConstVal::Int(v) => self.put(mutable, off, &v.to_le_bytes()[..l.size as usize]),
            ConstVal::Agg(vs) => {
                if let TyKind::Array(e, _) = *p.types.kind(ty) {
                    let size = p.layout(e, 0).unwrap().size as u32;
                    for (i, v) in vs.iter().enumerate() {
                        self.write(p, v, e, mutable, off + i as u32 * size);
                    }
                } else {
                    self.write_fields(p, vs, ty, 0, mutable, off);
                }
            }
            ConstVal::Repeat(v, n) => {
                let TyKind::Array(e, _) = *p.types.kind(ty) else { unreachable!() };
                let size = p.layout(e, 0).unwrap().size as u32;
                if !is_zero(v) && size > 0 {
                    for i in 0..*n as u32 {
                        self.write(p, v, e, mutable, off + i * size);
                    }
                }
            }
            ConstVal::Variant(i, vs) => {
                let tag = l.tag.unwrap();
                self.put(mutable, off, &l.discrs[*i as usize].to_le_bytes()[..tag.size as usize]);
                self.write_fields(p, vs, ty, *i, mutable, off);
            }
            ConstVal::Str(s) | ConstVal::Bytes(s) => {
                let target = self.string(p, *s);
                self.pointer(mutable, off, target);
                if l.size == 16 {
                    self.put(mutable, off + 8, &(p.strs[*s as usize].len() as u64).to_le_bytes());
                }
            }
            ConstVal::Ref(v, t, len) => {
                let target = self.add(p, v, *t, false);
                self.pointer(mutable, off, target);
                if let Some(n) = len {
                    self.put(mutable, off + 8, &n.to_le_bytes());
                }
            }
        }
    }
    fn write_fields(&mut self, p: &mut Program, vs: &[ConstVal], ty: Ty, variant: u32, mutable: bool, off: u32) {
        let l = p.layout(ty, 0).unwrap();
        for (i, v) in vs.iter().enumerate() {
            let t = field_ty(p, ty, variant, i as u32);
            self.write(p, v, t, mutable, off + l.offsets[variant as usize][i]);
        }
    }
    fn put(&mut self, mutable: bool, off: u32, bytes: &[u8]) {
        let s = if mutable { &mut self.data } else { &mut self.rodata };
        s.bytes[off as usize..off as usize + bytes.len()].copy_from_slice(bytes);
    }
    /// Stores a pointer to rodata.
    fn pointer(&mut self, mutable: bool, off: u32, target: u32) {
        let s = if mutable { &mut self.data } else { &mut self.rodata };
        s.relocs.push((off, target));
    }
}

/// The type of a tuple, struct or variant field.
pub fn field_ty(p: &Program, ty: Ty, variant: u32, field: u32) -> Ty {
    match p.types.kind(ty) {
        TyKind::Tuple(ts) => ts[field as usize],
        TyKind::Adt(a) => p.adts[*a as usize].variants[variant as usize].fields[field as usize].1,
        k => unreachable!("fields of {k:?}"),
    }
}
