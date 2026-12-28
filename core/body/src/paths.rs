//! Values that may have to be dropped, and their parts, as trees.

use crate::code::{LocalId, Proj};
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
}

/// All of one body.
#[derive(Default)]
pub struct Paths(Vec<Path>);

impl Index<PathId> for Paths {
    type Output = Path;
    fn index(&self, id: PathId) -> &Path {
        &self.0[id.index()]
    }
}
impl IndexMut<PathId> for Paths {
    fn index_mut(&mut self, id: PathId) -> &mut Path {
        &mut self.0[id.index()]
    }
}

impl Paths {
    pub fn clear(&mut self) {
        self.0.clear()
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
    /// The whole value of a variable.
    pub fn add_root(&mut self, local: LocalId) -> PathId {
        self.0
            .push(Path { local, parent: None, key: Proj::Deref, child: None, next: None, coarse: false });
        PathId::new(self.0.len() - 1)
    }
    /// The part `key` of `parent`; `coarse` if it is made now and cannot be named.
    pub fn part(&mut self, parent: PathId, key: Proj, coarse: bool) -> PathId {
        if let Some(there) = self.children(parent).find(|child| self[*child].key == key) {
            return there;
        }
        let new = PathId::new(self.0.len());
        let Path { local, child, .. } = self[parent];
        self.0
            .push(Path { local, parent: Some(parent), key, child: None, next: child, coarse });
        self[parent].child = Some(new);
        new
    }
    pub fn children(&self, path: PathId) -> impl Iterator<Item = PathId> + '_ {
        std::iter::successors(self[path].child, |child| self[*child].next)
    }
    pub fn root(&self, mut path: PathId) -> PathId {
        while let Some(parent) = self[path].parent {
            path = parent
        }
        path
    }
}
