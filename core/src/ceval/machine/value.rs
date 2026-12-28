//! What a register of the interpreter holds.

/// What a pointer leads to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Leads {
    /// To memory of the interpreter, a place in `Machine::memory`.
    Own(usize),
    /// To an object of the program, a place in `G::objs`.
    Object(u32),
}
/// `Leads` in 4 bytes. They have an order, for pointers that are compared.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Target(u32);
impl Target {
    /// From here on they are objects.
    const OBJECTS: u32 = 1 << 30;

    #[inline(always)]
    pub fn own(block: usize) -> Target {
        // The order has always begun with 1.
        Target(block as u32 + 1)
    }
    #[inline(always)]
    pub fn object(o: u32) -> Target {
        Target(Self::OBJECTS + o)
    }
    #[inline(always)]
    pub fn get(self) -> Leads {
        match self.0.checked_sub(Self::OBJECTS) {
            Some(o) => Leads::Object(o),
            None => Leads::Own(self.0 as usize - 1),
        }
    }
    #[inline(always)]
    pub fn is_object(self) -> bool {
        self.0 >= Self::OBJECTS
    }
    /// For an order among them.
    pub fn rank(self) -> i64 {
        self.0 as i64
    }
}
/// To byte `at` of its target, which may also lie outside of that.
#[derive(Clone, Copy, Debug)]
pub struct Pointer {
    pub at: i64,
    pub to: Target,
    /// Nobody may write through it: it comes from a `&x` with an `x` in which no cell is. `Note::Unwritable` says so.
    pub is_fixed: bool,
}
impl Pointer {
    pub fn start_of(to: Target) -> Pointer {
        Pointer { at: 0, to, is_fixed: false }
    }
    pub fn is_same(self, other: Pointer) -> bool {
        (self.to, self.at) == (other.to, other.at)
    }
}
#[derive(Clone, Copy, Debug)]
pub enum Value {
    /// A number, or what is left of one: `unset` has a bit for each byte that is not set.
    Number {
        v: i64,
        unset: u8,
    },
    Pointer(Pointer),
    /// Some bytes of a pointer, from this one on.
    Piece(Pointer, u8),
}
impl Default for Value {
    #[inline(always)]
    fn default() -> Value {
        Value::number(0)
    }
}
impl Value {
    #[inline(always)]
    pub fn number(v: i64) -> Value {
        Value::Number { v, unset: 0 }
    }
    /// A pointer to the start of that.
    #[inline(always)]
    pub fn start_of(to: Target) -> Value {
        Value::Pointer(Pointer::start_of(to))
    }
    #[inline(always)]
    pub fn object(o: u32) -> Value {
        Value::start_of(Target::object(o))
    }
    /// The number, if it is one and all of it is set.
    #[inline(always)]
    pub fn as_number(self) -> Option<i64> {
        match self {
            Value::Number { v, unset: 0 } => Some(v),
            _ => None,
        }
    }
    /// The pointer, if it is a whole one.
    #[inline(always)]
    pub fn as_pointer(self) -> Option<Pointer> {
        match self {
            Value::Pointer(p) => Some(p),
            _ => None,
        }
    }
    /// Is it a pointer or a part of one?
    #[inline(always)]
    pub fn is_of_pointer(self) -> bool {
        !matches!(self, Value::Number { .. })
    }
    /// Is it all there?
    #[inline(always)]
    pub fn is_whole(self) -> bool {
        matches!(self, Value::Number { unset: 0, .. } | Value::Pointer(_))
    }
    /// The number, whether it is set or not, or how far into its target a pointer leads.
    #[inline(always)]
    pub fn bits(self) -> i64 {
        match self {
            Value::Number { v, .. } => v,
            Value::Pointer(p) | Value::Piece(p, _) => p.at,
        }
    }
    /// The pointer `by` bytes further on. It may be just a number, for what has no size.
    #[inline(always)]
    pub fn moved(self, by: i64) -> Value {
        match self {
            Value::Number { v, unset } => Value::Number { v: v + by, unset },
            Value::Pointer(p) => Value::Pointer(Pointer { at: p.at + by, ..p }),
            Value::Piece(p, first) => Value::Piece(Pointer { at: p.at + by, ..p }, first),
        }
    }
}
