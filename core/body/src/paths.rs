//! Values that may have to be dropped, and their parts, as trees.

use crate::code::{LocalId, PlaceId, Proj};
use rustc_hash::FxHashMap;
use std::ops::{Index, IndexMut};

id_or_none!(PathId);

/// A value that may have to be dropped, or a part of one.
#[derive(Clone, Copy, Debug)]
pub struct Path {
    pub local: LocalId,
    pub parent: Option<PathId>,
    /// Which part of the parent it is.
    pub key: Proj,
    /// The last of its parts, and the one before this in the parent's list.
    child: Option<PathId>,
    next: Option<PathId>,
    /// Of an enum or array: `parts` cannot name it, as it may not be there.
    pub coarse: bool,
    /// How many fields with something to drop its struct, tuple or variant has, itself included; 0 if it has nothing to
    /// drop, or if its parent is there without it, as a `Box` is.
    pub fields: u32,
    /// Where it is, once something has asked.
    pub place: Option<PlaceId>,
}

/// All of one body.
#[derive(Default)]
pub struct Paths {
    all: Vec<Path>,
    parts: FxHashMap<(PathId, Proj), PathId>,
}

impl Index<PathId> for Paths {
    type Output = Path;
    fn index(&self, id: PathId) -> &Path {
        &self.all[id.index()]
    }
}
impl IndexMut<PathId> for Paths {
    fn index_mut(&mut self, id: PathId) -> &mut Path {
        &mut self.all[id.index()]
    }
}

impl Paths {
    pub fn clear(&mut self) {
        self.all.clear();
        self.parts.clear()
    }
    pub fn len(&self) -> usize {
        self.all.len()
    }
    /// The whole value of a variable.
    pub fn add_root(&mut self, local: LocalId) -> PathId {
        self.all.push(Path {
            local,
            parent: None,
            key: Proj::Deref,
            child: None,
            next: None,
            coarse: false,
            fields: 0,
            place: None,
        });
        PathId::new(self.all.len() - 1)
    }
    /// The part `key` of `parent`; `coarse` if it is made now and cannot be named.
    pub fn part(&mut self, parent: PathId, key: Proj, coarse: bool) -> PathId {
        if let Some(there) = self.parts.get(&(parent, key)) {
            return *there;
        }
        let new = PathId::new(self.all.len());
        let Path { local, child, .. } = self[parent];
        self.all.push(Path {
            local,
            parent: Some(parent),
            key,
            child: None,
            next: child,
            coarse,
            fields: 0,
            place: None,
        });
        self[parent].child = Some(new);
        self.parts.insert((parent, key), new);
        new
    }
    pub fn children(&self, path: PathId) -> impl Iterator<Item = PathId> + '_ {
        std::iter::successors(self[path].child, |child| self[*child].next)
    }
    /// Is all that its parent had to drop gone with it and those beside it?
    pub fn is_last(&self, path: PathId, is_gone: impl Fn(PathId) -> bool) -> bool {
        let Path { parent: Some(parent), key: Proj::Field { variant, .. }, fields: count @ 1.., .. } = self[path]
        else {
            return false;
        };
        let beside = self.children(parent).filter(|child| {
            let Path { key, fields, .. } = self[*child];
            fields > 0 && matches!(key, Proj::Field { variant: of, .. } if of == variant) && is_gone(*child)
        });
        beside.count() == count as usize
    }
    pub fn first_child(&self, path: PathId) -> Option<PathId> {
        self[path].child
    }
    pub fn next_child(&self, path: PathId) -> Option<PathId> {
        self[path].next
    }
    pub fn root(&self, mut path: PathId) -> PathId {
        while let Some(parent) = self[path].parent {
            path = parent
        }
        path
    }
}
