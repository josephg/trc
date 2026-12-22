# Layout of `repr(Rust)` types

SPEC 5. Sizes, alignments and offsets are to equal those of rustc 1.100, as programs and upstream tests assert them; `tools/layfuzz.py` compares random types.
Code: `core/src/layout.rs`.

## Rules, from `compiler/rustc_abi/src/layout.rs`
- *Niche*: a scalar in a type with bit patterns that no value has: (offset, kind, range of valid values, which may wrap). `bool`, `char`, references, fn pointers and
  tags have one, integers and raw pointers none. Of a struct, tuple or closure it is the largest one of its fields, of an array that of its element unless its length is 0; `UnsafeCell` hides it, `MaybeUninit` has none,
  `NonNull` one (`lang = "non_null"`).
- *Fields* are sorted by alignment, where a larger size that is a multiple of a higher power of two counts as such, then the field with the largest niche comes first. If its niche is then
  neither at the start nor at the end, the order that puts it last is tried too. Behind a tag the order is ascending. `repr(C)`, `packed`, and enums with `repr(int)` have rules of
  their own; an unsized (or `?Sized`) last field stays last
  (`Adt.tail`, decided by the definition and not by the arguments, so that `S<[u8; 4]>` can be seen as `S<[u8]>`). The size of a type without one is the offset of that field. A pointer to `dyn` has a niche in the vtable, also a raw one.
- *Enums*. A variant that holds something uninhabited and has no size is absent. With one variant left the enum is laid out as a struct and has no tag. Else two layouts compete, and the smaller one
  wins, then the one with the larger niche left, then the tagged one:
  *tagged*: tag at 0, as wide as the alignment behind it allows; *niche*: the largest variant keeps its place, all others fit before or after its niche, which holds their number.

## Decision
**The layout decides how a variant is written and recognised. Whoever knows the type while reading emits a plain load, compare or store for it; for types that only the instance
knows there are three IR operations that the backends resolve like `FIELD`.**

1. *Tables.* `Layout` stays one word. A second table by type, `lx`, has what only layouts and enums need: niche, "uninhabited", and for enums the encoding
   `Enc { off, kind, big, from, n, start, .. }`: variant `v` other than `big` is `start + (v - from)` in the scalar of `kind` at `off`; anything else there means `big`. A tagged enum holds discriminants there.
   Both are written before the layout is published, so whoever sees the layout sees them.
2. *Offsets.* Tuples get offsets in `offs` as `App` and closures have, no longer computed on the fly.
3. *IR.* `ISVAR` (is the enum at `a` of variant `b`), `DISC` (its discriminant), `SETVAR`. Used where `conc` does not hold. `ceval` evaluates them as well.
4. *One place each.* `Fx::tag`, `Fx::has`, `Fx::disc_at` in the front end, `Cg::unless` and `on_variant` in the backends (drop glue, clone glue, partly moved values), all from `G::says`, `is_variant` and `variant_of`.
   `Adt` has no tag any more. A tuple literal whose type is not known yet gets `FIELD`s for its elements, as the last one may change where the first is.
5. *C ABI.* The parts of an enum with a niche are those of its largest variant, so `Option<fn()>` and `Option<&T>` travel as pointers.

## What must hold
- A variant is written before its fields, and writing `big` writes nothing: its field brings the niche. So a value may be recognised only when all of it is there. Where a tag was enough up to now
  (partly built values in unwinding-free code have no reader) nothing changes.
- With unwinding this needs another look: glue that runs over an enum whose `big` field is not written yet would take what was in memory before for its variant. Whatever drops a value half built must go by drop flags,
  never by the variant.
- References, fns, and the addresses of what has no size are never 0 (run_bugs/niche_zero.rs); a zero would silently turn `Some` into `None`. In constants an address is no number, but known not to be 0 (`variant_of`).
- A reference into the payload can only store valid values, so it cannot change the variant.
- Copies of a whole value copy its padding; copies of a field only the field. No niche is in padding, but fields of small variants can be: fields are stored with their own size.
- Moving out of a part of `big` leaves its bits, so drop glue of what is left still sees the variant.
- Enums without fields stay scalars. Others stay in memory, also when they fit in a register: that is a separate step.

## Niches: where they come from and what they cost
**Generic types** have no layout, so no niche: `lx` is filled by `compute_layout`, for concrete types only, by whichever worker asks first, as `appoff` and `offs` are now (equal contents, offsets and
`lx` before `lay`). In a generic body, and for a type that inference has not settled yet, the three operations stand for what is not known; the instance resolves them.

**Imported types**: `lx` goes into the image beside `lay` and `appoff`, for the concrete types it has. `Option<lib::S>` that only the user has is computed there from the entry of `lib::S`; private fields
matter to nobody, since the niche of a struct is one record. `LAYOUT` goes up, so old images are refused.

**Reading**, against today's `load tag; compare; branch`:

| | arm64, x86-64 | wasm |
|---|---|---|
| two variants, or variant `v` other than `big` | the same: load the niche, compare with a constant; `None` of a pointer is a compare with 0 | the same |
| `big` among more than two | load, subtract, unsigned compare (just the compare if the niche values are all above or below the valid ones): at most one more instruction | one more constant and `sub` |
| the discriminant itself (`as`, `Hash`, `==`, `<` of enums with fields) | load, subtract, compare, select: 2-3 more | the same with `select` |
| constants that do not fit an immediate (`char`: 0x110000) | one more `mov` on arm64 | - |

A `match` loads the niche once (`tagc`, as now) and compares per arm. `None` as a value is one store of 8 bytes instead of a tag; `Some(x)` is no store besides `x`. To be measured on r100, r1m, k100, m1 and on the running time of
their programs, before and after.

**`dyn`**: `&dyn T` and `&[T]` are one case, a pair whose niche is the data pointer at offset 0, `1..=MAX`. rustc takes the data pointer too when both words have a niche of the same size (vtable pointers are not null
either; `scalar_pair` prefers the first). So nothing has to know about vtables, `None` is a zero data pointer, and there is exactly one value to spare: `Option<Option<&dyn T>>` is 24 bytes in rustc, and will be here.
Raw fat pointers: `*const dyn T` has a niche in its vtable pointer, `*const [T]` none.

**128 bits**: `i128` and `u128` have no niche, `Option<i128>` is 32 bytes with a tag of 16 (it is widened up to the alignment, only the first 8 bytes need be read: values are small, but all 16 are written). A niche may lie
beside one: `(u8, i128, bool)` and its `Option` are both 32. The only niche *in* 16 bytes is `NonZero<u128>`, which core here does not have yet; a kind of 16 bytes is left out, and such a type would fail loudly instead of getting
a tag of its own silently.
