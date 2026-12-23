#!/usr/bin/env python3
"""takealloc.py RUST_CHECKOUT [OUT] : writes core/src/lib/vec.rs: Vec, Cow, ToOwned and what they need of library/alloc of the real one, over our Layout, allocator and Box.
It makes the changes in the text that our core and compiler need; one that does not apply is an error, so that another version of rust is noticed."""
import os, re, sys
A = os.path.expanduser(sys.argv[1]) + '/library/alloc/src/'
ind=lambda s: ''.join('    '+l if l.strip() else l for l in s.splitlines(True))
def item(s,a,to=''):  # replaces the item that begins at a, up to the end of its braces
    i=s.index(a); j=i; d=0
    while s[j]!='{': j+=1
    while True:
        d+={'{':1,'}':-1}.get(s[j],0); j+=1
        if not d: break
    if s[j:j+1]=='\n': j+=1
    return s[:i]+to+s[j:]
def attr(s,names):
    out=[];k=0
    for m in re.finditer(r'^[ \t]*#!?\[(?:'+names+r')\b',s,re.M):
        if m.start()<k: continue
        out.append(s[k:m.start()]); j=s.index('[',m.start()); d=0;q=False
        while True:
            c=s[j]
            if c=='"' and s[j-1]!='\\': q=not q
            if not q: d+={'[':1,']':-1}.get(c,0)
            j+=1
            if not d: break
        while s[j] in ' \n': j+=1
        # keep the indentation of what follows
        t=s.rfind('\n',0,j)+1; k=t if s[t:j].strip()=='' else j
    out.append(s[k:]); return ''.join(out)
def clean(s):
    s=re.sub(r'^[ \t]*//.*\n','',s,flags=re.M); s=re.sub(r'(?<=[;,{}) ]) //[^"\n]*$','',s,flags=re.M)
    s=attr(s,'stable|unstable|must_use|doc|cfg_attr|unstable_feature_bound|rustc_\\w+|optimize|rustfmt::skip|allow|deny|track_caller|diagnostic::\\w+')
    s=re.sub(r'[ \t]*#\[cfg\(not\((any\()?no_global_oom_handling(, test\))?\)\)\]\n?','',s)
    s=re.sub(r'\bconst ((?:unsafe )?(?:impl|trait)\b)',r'\1',s); s=re.sub(r' \+ \[const\] Destruct\b','',s); s=re.sub(r'\[const\] Destruct \+ ','',s); s=re.sub(r'\[const\] ','',s); s=re.sub(r'#\[may_dangle\] ','',s); s=s.replace('const |','|')
    s=re.sub(r'\bcore::','crate::',s); s=re.sub(r'\n{2,}','\n',s); return s
def mod(name,s,vis=''): return vis+'mod '+name+' {\n'+ind(s)+'}\n'
rd=lambda f: clean(open(A+f).read())
def sub(s,a,b,n=1):
    assert s.count(a)>=1,a; return s.replace(a,b)
def nouse(s): return re.sub(r'^(pub(\(crate\))? )?use [^;]*;\n','',s,flags=re.M)
def comments(s): s=re.sub(r'\n[ \t]*/\*.*?\*/(?=\n)','',s,flags=re.S); s=re.sub(r'^[ \t]*//.*\n','',s,flags=re.M); return s
def dbg(s):  # Debug and Display have no methods yet
    out=''; 
    while True:
        m=re.search(r'^(?:unsafe )?impl[^{;]*?fmt::(Debug|Display) for [^{]*\{',s,re.M)
        if not m: return out+s
        t=item(s[m.start():],'impl'); body=m[0][:-1].rstrip()
        out+=s[:m.start()]+(body+' {}\n' if m[1]=='Debug' else ''); s=t
nodef='#[stable(feature = "allocator_api", since = "1.100.0")] '
FMT = True
COLL = False # maps, sets, queues, heaps and lists too
def fin(s): return comments((lambda s: s if FMT else dbg(s))(re.sub(r'#\[stable\([^\]]*\)\] ?','',s)))
# --- raw_vec
r=rd('raw_vec/mod.rs'); r=re.sub(r'#\[cfg\(test\)\]\nmod tests;\n','',r); r=nouse(r)
r=sub(r,'type Cap = crate::num::niche_types::UsizeNoHighBit;\nconst ZERO_CAP: Cap = unsafe { Cap::new_unchecked(0) };\n','type Cap = usize;\nconst ZERO_CAP: Cap = 0;\n')
r=sub(r,'if T::IS_ZST { ZERO_CAP } else { unsafe { Cap::new_unchecked(cap) } }','if T::IS_ZST { ZERO_CAP } else { cap }')
r=re.sub(r'unsafe \{ Cap::new_unchecked\((\w+)\) \}',r'\1',r); r=r.replace('self.cap.as_inner()','self.cap')
r=sub(r,'    ptr: NonNull<u8>,\n    cap: Cap,','    pub(crate) ptr: NonNull<u8>,\n    pub(crate) cap: Cap,'); r=sub(r,'    inner: RawVecInner<A>,\n    _marker','    pub(crate) inner: RawVecInner<A>,\n    _marker'); r=sub(r,'\nstruct RawVecInner','\npub(crate) struct RawVecInner')
r=re.sub(r'impl<A: Allocator \+ UnwindSafe> UnwindSafe for RawVecInner<A> \{\}\n','',r)
r=r.replace('NonNull::without_provenance(align.as_nonzero_usize())','unsafe { NonNull::new_unchecked(align.as_usize() as *mut u8) }').replace('NonNull::without_provenance(elem_layout.alignment().as_nonzero_usize())','unsafe { NonNull::new_unchecked(elem_layout.align() as *mut u8) }')
r='use crate::{alloc::{handle_alloc_error, Allocator, Global, Layout}, boxed::Box, cmp, collections::{TryReserveError, TryReserveErrorKind::*}, hint, marker::PhantomData, mem::{Alignment, ManuallyDrop, MaybeUninit, SizedTypeProperties}, ptr::{self, NonNull}};\n'+r
r=sub(r,'self.inner.non_null()','self.inner.ptr.cast()'); r=sub(r,'        self.inner.ptr()\n','        self.inner.ptr.as_ptr() as *mut T\n'); r=sub(r,'self.inner.capacity(size_of::<T>())','if T::IS_ZST { usize::MAX } else { self.inner.cap }'); r=sub(r,'self.inner.allocator()','&self.inner.alloc')
i=r.index('    #[inline]\n    const fn ptr<T>(&self)'); j=r.index('    #[inline]\n    const fn capacity(&self, elem'); r=r[:i]+r[j:]
r=item(r,'    #[inline]\n    const fn allocator(&self) -> &A'); r=fin(r)
# --- vec
v=rd('vec/mod.rs'); v=nouse(v); v=re.sub(r'^mod \w+;\n','',v,flags=re.M); v=re.sub(r'^#\[cfg\(all\(target_arch = "aarch64", target_feature = "sve"\)\)\]\n','',v,flags=re.M)
v=re.sub(r'#\[lint::\w+\]\n\s*','',v); v=re.sub(r'        ub_checks::assert_unsafe_precondition!\(.*?\n        \);\n','',v,flags=re.S)
v=item(v,'        #[cfg(all(target_arch = "aarch64", target_feature = "sve"))]')
v=item(v,'    pub const fn const_make_global'); v=item(v,'    #[expect(private_bounds)]\n    pub fn recycle')
v=v.replace(v[v.index('unsafe trait Recyclable'):v.index('impl<T: Clone> Vec<T, Global>')],'')
v=item(v,'const fn dedup_simd_chunk_size'); v=item(v,'fn find_first_duplicate'); i=v.index('        if let Some(chunk_size) = dedup_simd'); j=v.index('            self.dedup_by(|a, b| a == b);\n        }\n',i); v=v[:i]+'        self.dedup_by(|a, b| a == b);\n'+v[j+len('            self.dedup_by(|a, b| a == b);\n        }\n'):]
v=v.replace('crate::intrinsics::aggregate_raw_ptr::<*const [T], _, _>(self.as_ptr(), self.len)','ptr::slice_from_raw_parts(self.buf.inner.ptr.as_ptr() as *const T, self.len)').replace('crate::intrinsics::aggregate_raw_ptr::<*mut [T], _, _>(self.as_mut_ptr(), self.len)','ptr::slice_from_raw_parts_mut(self.buf.inner.ptr.as_ptr() as *mut T, self.len)')
v=sub(v,'        let len = self.len;\n        unsafe { intrinsics::assume(len <= T::MAX_SLICE_LEN) };\n        len\n','        self.len\n')
v=sub(v,'self.buf.ptr()','self.buf.inner.ptr.as_ptr() as *mut T')
v=sub(v,'        let _ = self.push_mut(value);\n','        let len = self.len;\n        if len == self.buf.capacity() {\n            self.buf.grow_one();\n        }\n        unsafe {\n            ptr::write((self.buf.inner.ptr.as_ptr() as *mut T).add(len), value);\n        }\n        self.len = len + 1;\n')
v=sub(v,'                crate::hint::assert_unchecked(self.len < self.capacity());\n                Some(ptr::read(self.as_ptr().add(self.len())))','                Some(ptr::read((self.buf.inner.ptr.as_ptr() as *const T).add(self.len)))')
v=sub(v,'pub const fn with_capacity(','pub fn with_capacity(')
v=sub(v,'Vec { buf: RawVec::new(), len: 0 }','Vec { buf: RawVec::new(), len: 0 }')
i=v.index('#[deprecated'); v=v[:i]+item(v[i:],'#[deprecated')
v=sub(v,'unsafe impl<T: Destruct, A: Allocator> Drop\n    for Vec<T, A>\n','unsafe impl<T, A: Allocator> Drop for Vec<T, A>\n'); v=v.replace('impl<T: Destruct, A: Allocator, const N: usize>\n    TryFrom','impl<T, A: Allocator, const N: usize> TryFrom')
v=re.sub(r'\n            debug_assert_eq!\(\n\s*low,.*?\n            \);','',v,flags=re.S)
v=v.replace('begin.wrapping_byte_add(me.len())','(begin as *const u8).wrapping_add(me.len()) as *const T')
sm=''
for f in 'set_len_on_drop spec_extend_with spec_extend spec_from_elem spec_from_iter_nested spec_from_iter peek_mut extract_if drain splice cow into_iter partial_eq'.split():
    t=nouse(rd('vec/'+f+'.rs')); t=t.replace('pub(super) ',''); t=re.sub(r'#\[derive\(Debug\)\]\n','',t)
    if f=='spec_from_elem': t=t[:t.index('impl<T: Clone + IsZero>')]+'''/// Memory full of zeros does for these.
macro_rules! zeroed { ($($t:ty)*) => { $(impl SpecFromElem for $t {
    fn from_elem<A: Allocator>(elem: $t, n: usize, alloc: A) -> Vec<$t, A> {
        if elem == (0 as $t) { return Vec { buf: RawVec::with_capacity_zeroed_in(n, alloc), len: n }; }
        let mut v = Vec::with_capacity_in(n, alloc);
        v.extend_with(n, elem);
        v
    }
})* } }
zeroed! { i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize }
'''
    if f=='into_iter':
        if not COLL: t=item(t,'    #[inline]\n    pub(crate) fn into_vecdeque')
        else: t=sub(t,'-> VecDeque<T, A>','-> crate::vec_deque::VecDeque<T, A>'); t=sub(t,' VecDeque::from',' crate::vec_deque::VecDeque::from'); t=sub(t,'this.ptr.offset_from_unsigned(this.buf)','(this.ptr.as_ptr() as *const T).offset_from_unsigned(this.buf.as_ptr())')
        i=t.index('macro non_null'); j=t.index('pub struct IntoIter'); t=t[:i]+t[j:]
        t=re.sub(r'non_null!\((\w+(?:\.\w+)*), T\)',r'\1',t)
        t=t.replace('impl<T: UnwindSafe, A: Allocator + UnwindSafe> UnwindSafe for IntoIter<T, A> {}\n','')
        for n in ('advance_by','next_chunk<','next_chunk_back<','advance_back_by','try_fold<'): t=item(t,re.search(r'    #\[inline\]\n    fn '+n,t)[0])
        t=item(t,'    unsafe fn __iterator_get_unchecked'); t=t[:t.index('#[unsafe(rustc_allow')]+t[t.index('impl<T: Clone, A: Allocator + Clone> Clone for IntoIter'):t.index('unsafe impl<T, A: Allocator> InPlaceIterable')]
        t=t.replace('unsafe impl<T, A: Allocator> TrustedFused for IntoIter<T, A> {}\n','')
        t=t.replace('self.end = self.end.wrapping_byte_sub(1);','self.end = (self.end as *const u8).wrapping_sub(1) as *const T;').replace('self.end.cast_mut()','self.end as *mut T')
        t=t.replace('self.end.addr().wrapping_sub(self.ptr.as_ptr().addr())','(self.end as usize).wrapping_sub(self.ptr.as_ptr() as usize)')
        t=t.replace('self.end.offset_from_unsigned(self.ptr)','self.end.offset_from(self.ptr.as_ptr()) as usize').replace('self.ptr == self.end {','self.ptr.as_ptr() as *const T == self.end {').replace('self.ptr != self.end {','self.ptr.as_ptr() as *const T != self.end {').replace('self.ptr == self.end\n','self.ptr.as_ptr() as *const T == self.end\n')
        t=t.replace('''            let old = self.ptr;
            self.ptr = unsafe { old.add(1) };
            old
        };
        Some(unsafe { ptr.read() })''','''            let old = self.ptr;
            self.ptr = unsafe { NonNull::new_unchecked(old.as_ptr().add(1)) };
            old
        };
        Some(unsafe { ptr::read(ptr.as_ptr()) })''').replace('self.ptr.read()','ptr::read(self.ptr.as_ptr())').replace('self.ptr = unsafe { self.ptr.add(1) };','self.ptr = unsafe { NonNull::new_unchecked(self.ptr.as_ptr().add(1)) };')
    if f=='partial_eq':
        t=re.sub(r'\$\(#\[\$stability:meta\]\)\+ ','',t); t=re.sub(r'        \$\(#\[\$stability\]\)\+\n','',t); t=t.replace('($($const:ident, )? [$','([$').replace('$($const)? impl','impl').replace('$([$const])? ','').replace('{ const, [','{ ['); t=re.sub(r',? #\[(rustc|stable).*\] \}',' }',t); t=t.replace(')?, ) =>',')?) =>')
        t=re.sub(r'// .*\n','',t)
    sm+=t
v+=sm
v='use crate::{alloc::{Allocator, AllocatorNightly, Global}, borrow::{Cow, ToOwned}, boxed::Box, clone::TrivialClone, cmp::{self, Ordering}, collections::{retain::retain_raw, TryReserveError}, fmt, hash::{Hash, Hasher}, hint, iter::{self, Extend, FusedIterator, TrustedLen}, marker::PhantomData, mem::{self, ManuallyDrop, MaybeUninit, SizedTypeProperties}, ops::{self, Deref, DerefMut, Index, IndexMut, Range, RangeBounds}, ptr::{self, NonNull}, raw_vec::RawVec, slice::{self, SliceIndex}};\n'+v
v=fin(v)
v=v.replace('unsafe impl<T, A: Allocator> ops::DerefPure for Vec<T, A> {}\n','')
v=re.sub(r'(ExactSizeIterator for \w+<[^{]*\{)\n    fn is_empty\(&self\) -> bool \{\n.*?\n    \}\n',r'\1\n',v,flags=re.S)
v=sub(v,'spare_ptr.cast_uninit()','spare_ptr.cast::<MaybeUninit<T>>()'); v=sub(v,'crate::slice::SpecCloneIntoVec::','crate::slice_alloc::SpecCloneIntoVec::')
v=v.replace('super::Vec','Vec'); v=sub(v,'self.spec_extend(iterator.cloned())','<Self as SpecExtend<T, iter::Cloned<I>>>::spec_extend(self, iterator.cloned())')
v+='''/// `vec![a, b]`
pub fn from_array<T, const N: usize>(a: [T; N]) -> Vec<T> { let mut v = Vec::with_capacity(N); unsafe { ptr::write(v.as_mut_ptr() as *mut [T; N], a); v.set_len(N); } v }
'''
# --- collections
c=rd('collections/mod.rs'); c=c[c.index('#[derive(Clone, PartialEq, Eq, Debug)]'):c.index('trait SpecExtend<I')]; c=re.sub(r'#\[cfg\(test\)\]\npub use .*\n','',c); c=c.replace('#[cfg(not(test))]\n','')
c=re.sub(r'^impl Display for','impl fmt::Display for',c,flags=re.M); c=fin(c)
rt=nouse(rd('collections/retain.rs'))
COLLS='''pub use crate::{binary_heap, linked_list, vec_deque, binary_heap::BinaryHeap, btree::{map::BTreeMap, set::BTreeSet}, linked_list::LinkedList, vec_deque::VecDeque};
pub mod btree_map { pub use crate::btree::map::*; }
pub mod btree_set { pub use crate::btree::set::*; }
'''
c='''use crate::{alloc::{Layout, LayoutError}, fmt};
'''+(COLLS if COLL else '')+c+'pub(crate) mod retain {\n'+ind('use crate::{cmp, hint, mem, ptr};\n'+rt)+'}\n'
# --- borrow
b=nouse(rd('borrow.rs')); b=fin(b); b=re.sub(r'unsafe impl[^\n]*DerefPure for[^\n]*\{\}\n','',b)
b='''use crate::{borrow::{Borrow, BorrowMut}, cmp::Ordering, fmt, hash::{Hash, Hasher}, ops::{Add, AddAssign, Deref}, string::String};
use Cow::*;
'''+b
if not FMT: b=b.replace(' + ToOwned<Owned: fmt::Debug>',' + ToOwned')
# --- slice
s=nouse(rd('slice.rs')); s=re.sub(r'#\[deprecated[^\n]*\]\n','',s)
s='use crate::{alloc::{Allocator, Global}, borrow::{Borrow, BorrowMut, ToOwned}, boxed::Box, clone::TrivialClone, cmp::Ordering::{self, Less}, iter::Extend, mem::{self, MaybeUninit}, ptr, slice::sort, vec::Vec};\n'+s
s=s.replace('for (i, b) in s.iter().enumerate().take(slots.len()) {','for (i, b) in s.iter().enumerate() {').replace('vec![]','Vec::new()'); s=fin(s)
# --- string
t=nouse(rd('string.rs')); t=re.sub(r'unsafe impl[^\n]*DerefPure for[^\n]*\{\}\n','',t); t=re.sub(r'impl Error for[^\n]*\{\}\n','',t)
t=sub(t,'let additional: Saturating<usize> = slice.iter().map(|x| Saturating(x.len())).sum();\n        self.reserve(additional.0);','let additional = slice.iter().fold(0usize, |n, x| n.saturating_add(x.len()));\n        self.reserve(additional);'); t=sub(t,'len + additional.0','len + additional')
for n in ('FromCharIterSpec','SpecExtendChars','SpecToString'): t=item(t,f'impl {n} for crate::str::EscapeDefault')
t=item(t,'impl SpecExtendStr for [&str] {'); t=item(t,'#[inline]\nfn escape_unicode_into'); t=item(t,'impl String {\n    #[inline]\n    fn extend_from_escape_default')
t='use crate::{alloc::Allocator, ascii, borrow::{Cow, ToOwned}, boxed::Box, collections::TryReserveError, fmt, hash, iter::{from_fn, FusedIterator}, mem::MaybeUninit, ops::{self, Add, AddAssign, Range, RangeBounds}, ptr, slice, str::{self, from_utf8_unchecked_mut, pattern::{Pattern, Utf8Pattern}, CharIndices, Chars, FromStr, Utf8Error}, str_alloc::from_boxed_utf8_unchecked, vec::{self, Vec}};\n'+t; t=fin(t)
t=sub(t,'chain(crate::iter::once((front, self.len())))','chain(Some((front, self.len())))')
t=sub(t,'let _ = self.bytes.advance_by(offset);','self.bytes.nth(offset - 1);'); t=sub(t,'let _ = self.bytes.advance_back_by(len - idx);','self.bytes.nth_back(len - idx - 1);')
t+='''pub fn format(args: fmt::Arguments<'_>) -> String {
    #[cold]
    fn format_inner(args: fmt::Arguments<'_>) -> String {
        let capacity = args.estimated_capacity();
        let mut output = String::with_capacity(capacity);
        fmt::Write::write_fmt(&mut output, args).expect("a formatting trait implementation returned an error when the underlying stream did not");
        output
    }
    args.as_str().map_or_else(|| format_inner(args), ToOwned::to_owned)
}
'''
# --- str
e=nouse(rd('str.rs')); e='use crate::{borrow::{Borrow, BorrowMut, ToOwned}, boxed::Box, iter::FusedIterator, mem::{self, MaybeUninit}, ptr, slice::SliceIndex, slice_alloc::{Concat, Join}, str::{self, *, pattern::{DoubleEndedSearcher, Pattern, ReverseSearcher, Searcher, Utf8Pattern}}, string::String, unicode::conversions, vec::Vec};\n'+e; e=fin(e)
e=sub(e,'.try_fold(n, usize::checked_add)','.fold(Some(n), |n, x| n?.checked_add(x))'); e=sub(e,'match iter.skip_while(|&c| c.is_case_ignorable()).next() {','let mut iter = iter;\n        match iter.find(|c| !c.is_case_ignorable()) {')
# --- boxed
h=nouse(rd('boxed/convert.rs')); de=h[h.index("impl<'a, E: Error + 'a> From<E> for Box<dyn Error + 'a>"):]; h=h[:h.index("impl<T: ?Sized + 'static, A: Allocator> Box<T, A>")]
h='use crate::{alloc::{Allocator, StaticAllocator}, borrow::Cow, boxed::Box, pin::Pin, vec::Vec};\n'+fin(h)
n=nouse(rd('boxed/iter.rs')); n=re.sub(r'(unsafe )?impl<[^\n]*(!Iterator|TrustedLen|AsyncIterator|AsVecIntoIter|UseCloned|Share|CloneFromCell|Error) for[^\n]*\{\}\n','',n); n=item(n,'impl<S: ?Sized + AsyncIterator'); n=re.sub(r'    fn (advance_by|advance_back_by|next_chunk|next_chunk_back)\b.*?\n    \}\n','',n,flags=re.S); n=re.sub(r'(    fn is_empty\(&self\)[^}]*\}\n)','',n)
n='use crate::{alloc::{Allocator, Global}, borrow::Cow, boxed::Box, fmt, iter::FusedIterator, slice, string::String, vec::{self, Vec}};\n'+fin(n)
fix=lambda s: re.sub(r'unsafe (impl<[^{]*?\bDrop\b)',r'\1',s)
out='// `Vec`, `Cow` and their like, from library/alloc of Rust (Copyright (c) The Rust Project Contributors, MIT or Apache-2.0). Changed where our core has less, and what is called often calls less: nothing is inlined.\n'
# A trait with bounds on more than `Self` makes the compiler look at the bounds of every item, see `well_formed`.
s=sub(s,'trait SpecCloneIntoVec<T, A: Allocator> {\n    fn clone_into(&self, target: &mut Vec<T, A>);','trait SpecCloneIntoVec<T, A> {\n    fn clone_into(&self, target: &mut Vec<T, A>) where A: Allocator;')
out+=mod('collections',c,'pub ')+mod('borrow_alloc',b,'pub(crate) ')+mod('raw_vec',fix(r),'pub(crate) ')+mod('vec',fix(v),'pub ')+mod('slice_alloc',s,'pub(crate) ')+mod('box_convert',h)+mod('box_iter',n,'pub(crate) ')+mod('string',fix(t),'pub ')+mod('str_alloc',e,'pub(crate) ')
# --- maps, queues, heaps, Rc: whole modules with their own `use`
def tree(d,name,vis,more={}):  # the module in directory or file `d`, with its submodules in place
    p=A+d; p=p if os.path.exists(p+'.rs') else p+'/mod'; s=rd(p[len(A):]+'.rs'); base=d
    s=re.sub(r'#\[cfg\(test\)\]\n(mod \w+;|use [^;]*;)\n','',s); s=re.sub(r'^mod tests;\n','',s,flags=re.M)
    s=re.sub(r'^((?:pub(?:\([^)]*\))? )?)mod (\w+);\n',lambda m: tree(base+'/'+m[2],m[2],m[1],more),s,flags=re.M)
    for a,b in more.get(name,[]):
        if a.startswith('item:'): s=item(s,a[5:],b)
        else: s=sub(s,a,b)
    s=re.sub(r'^(unsafe )?impl[^{;]*\b(DerefPure|UnwindSafe|RefUnwindSafe|TrustedRandomAccess|TrustedRandomAccessNoCoerce|InPlaceIterable|SourceIter|TrustedFused|AsyncIterator|AsVecIntoIter|UseCloned|Share|CloneFromCell|Error)\s+for\b[^{]*\{(\}\n|\n.*?^\}\n)','',s,flags=re.M|re.S)
    s=re.sub(r'^impl[^\n{]*\bError for[^\n]*\{\}\n|^use crate::error::Error;\n','',s,flags=re.M)
    k=0
    while (m:=re.compile(r'^impl[^\n{;]*\bExactSizeIterator\s+for\b',re.M).search(s,k)):
        t=item(s[m.start():],'impl'); body=s[m.start():len(s)-len(t)]; b2=body
        if 'fn is_empty' in body: b2=item(body,re.search(r'(    #\[inline\]\n)?    fn is_empty',body)[0])
        s=s[:m.start()]+b2+t; k=m.start()+len(b2)
    # What our `Iterator` does not have, and what needs `try` blocks of any type.
    for n in LACK:
        while (m:=re.search(r'(    #\[inline\]\n)?    (pub )?(unsafe )?fn '+n+r'\b',s)): s=item(s,m[0])
    return mod(name,s,vis)
LACK=('try_map','advance_by','advance_back_by','next_chunk','next_chunk_back','__iterator_get_unchecked','try_rfold','rfold')
# Rust 1.100 drops what is in a map in the order of the keys, later ones node by node.
CH={'map': [('item:unsafe impl<K, V, A: AllocatorClone> Drop for BTreeMap<K, V, A>','impl<K, V, A: AllocatorClone> Drop for BTreeMap<K, V, A> {\n    fn drop(&mut self) {\n        drop(unsafe { ptr::read(self) }.into_iter())\n    }\n}\n')], 'arc': [('{self, Atomic}','{self, AtomicUsize}'), ('Atomic<usize>','AtomicUsize'), ('{CloneToUninit, Share, UseCloned}','CloneToUninit'), ('DerefMut, DerefPure, ','DerefMut, '), ('use crate::panic::{RefUnwindSafe, UnwindSafe};\n',''), ('use crate::ops::{Residual, Try};\n',''), ('use crate::cell::CloneFromCell;\n','')], 'rc': [('{Cell, CloneFromCell}','Cell'), ('{CloneToUninit, Share, UseCloned}','CloneToUninit'), ('DerefMut, DerefPure, ','DerefMut, '), ('use crate::panic::{RefUnwindSafe, UnwindSafe};\n',''), ('use crate::ops::{Residual, Try};\n','')], 'spec_extend': [('self.spec_extend(iterator.copied())','<Self as SpecExtend<T, Copied<I>>>::spec_extend(self, iterator.copied())')], 'linked_list': [('source_iter.is_empty()','(source_iter.len() == 0)'), ('use super::SpecExtend;\n','trait SpecExtend<I: IntoIterator> { fn spec_extend(&mut self, iter: I); }\n')], 'binary_heap': [('use crate::vec::AsVecIntoIter;\n',''), ('InPlaceIterable, SourceIter, TrustedFused, ','')], 'vec_deque': [('ByRefSized, ',''),('ByRefSized(&mut iter)','iter.by_ref()')], **{n: [(', TrustedRandomAccess, TrustedRandomAccessNoCoerce','')] for n in ('iter','iter_mut')}}
# --- dyn Error
de+=''.join(re.search(p+r'.*?^}\n',nouse(rd(f)),re.M|re.S)[0] for f,p in (('boxed.rs',r'^impl<E: Error, A: Allocator> Error for Box'),('rcs/arc.rs',r'^impl<T: crate::error::Error \+ \?Sized> crate::error::Error for Arc')))
de+='impl Error for crate::string::FromUtf8Error {}\nimpl Error for crate::string::FromUtf16Error {}\nimpl Error for crate::collections::TryReserveError {}\n'
de='use crate::{alloc::Allocator, borrow::Cow, boxed::Box, error::{self, Error}, fmt, string::String, sync::Arc};\n'+fix(de)
coll='// `BTreeMap`, `VecDeque` and their like, from library/alloc of Rust (Copyright (c) The Rust Project Contributors, MIT or Apache-2.0), by tools/takealloc.py.\n'
if COLL: coll+=fix(comments(''.join(tree('collections/'+m,m,'pub ' if m!='btree' else 'pub(crate) ',CH) for m in ('btree','vec_deque','binary_heap','linked_list'))))
coll+=mod('box_error',comments(de))
coll+=fix(comments(tree('rcs/rc','rc','pub ',CH)+tree('rcs/arc','arc','pub(crate) ',CH)))
open(os.path.dirname(os.path.abspath(__file__)) + '/../core/src/lib/coll.rs', 'w').write(coll)
open(sys.argv[2] if len(sys.argv) > 2 else os.path.dirname(os.path.abspath(__file__)) + '/../core/src/lib/vec.rs', 'w').write(out)
