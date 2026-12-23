#!/usr/bin/env python3
"""checkfuzz.py CC [-n N] [-s SEED] [-j JOBS] [--tmp DIR] [--cc-args STR]: random arithmetic through fns of the library (operators as fns, sum, product, fold, pow, abs, NonZero, Wrapping ..)
with values at the ends of their types, each case in a `catch_unwind`: which ones panic, with which message, and what the others give must be as with rustc. The options about
overflow checks, debug assertions and -O go round with the seed: a fn of the library checks as it was made or as the program does, wherever its body is taken in."""
import argparse, collections, os, random, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
ap = argparse.ArgumentParser(description=__doc__); ap.add_argument('cc'); ap.add_argument('-n', type=int, default=16); ap.add_argument('-s', type=int, default=1); ap.add_argument('-j', type=int, default=3); ap.add_argument('--tmp', default=''); ap.add_argument('--cc-args', default=''); a = ap.parse_args()
D = a.tmp or tempfile.mkdtemp(); os.makedirs(D, exist_ok=True)
SETS=['','-O','-O -C overflow-checks=on','-C overflow-checks=off','-C debug-assertions=off','-C debug-assertions=off -C overflow-checks=on','-O -C debug-assertions=on','-O -C debug-assertions=on -C overflow-checks=off']
BIN=['Add::add','Sub::sub','Mul::mul']; DIV=['Div::div','Rem::rem']
def prog(seed):
    r=random.Random(seed); out=[]
    for i in range(120):
        sg=r.random()<.6; b=r.choice([8,16,32,64,128,0]); t=('i' if sg else 'u')+(str(b) if b else 'size')
        def v():
            c=['1','2','3','7',t+'::MAX',t+'::MIN','(%s::MAX/2)'%t,'(%s::MAX-1)'%t,'0','5']+(['-1','-1','-2','(%s::MIN+1)'%t,'(%s::MIN/2)'%t] if sg else [])
            return '%s::<%s>(%s)'%(r.choice(['bb','bb','std::convert::identity']),t,r.choice(c))
        x,y,z=v(),v(),v(); o=r.choice(BIN+DIV); p=r.choice(BIN); sh=r.choice(['Shl::shl','Shr::shr']); n='bb(%du32)'%r.choice([0,1,3,7,8,15,16,31,32,63,64,65,127,128,200])
        A={'Add':'add','Sub':'sub','Mul':'mul','Div':'div','Rem':'rem'}[o.split(':')[0]]
        L=['%s(%s, %s)'%(o,x,y),'%s(&%s, &%s)'%(o,x,y),'%s(%s, %s)'%(sh,x,n),'%s(&%s, &%s)'%(sh,x,n),'{ let mut a = %s; %sAssign::%s_assign(&mut a, %s); a }'%(x,o.split(':')[0],A,y),
         '{ let mut a = %s; %sAssign::%s_assign(&mut a, %s); a }'%(x,sh.split(':')[0],sh[5:],n),
         '[%s, %s, %s].iter().sum::<%s>()'%(x,y,z,t),'[%s, %s, %s].into_iter().product::<%s>()'%(x,y,z,t),'[%s, %s].iter().copied().reduce(%s)'%(x,y,o),'vec![%s, %s, %s].into_iter().fold(%s, %s)'%(x,y,z,v(),p),
         'Some(%s).map(|a| %s(a, %s))'%(x,o,y),'Some(%s).zip(Some(%s)).map(|(a, b)| a %s b)'%(x,y,r.choice('+-*/%')),'gen(%s, %s)'%(x,y),'gen2(&[%s, %s], %s)'%(x,y,o),
         'Wrapping(%s) %s Wrapping(%s)'%(x,r.choice('+-*'),y),'(Wrapping(%s) %s 5usize).0'%(x,r.choice(['<<','>>'])),'%s.wrapping_%s(%s)'%(x,r.choice(['add','sub','mul']),y),'%s.wrapping_%s(%s)'%(x,r.choice(['shl','shr']),n),
         '%s.checked_%s(%s)'%(x,r.choice(['add','sub','mul','div','rem']),y),'%s.overflowing_%s(%s)'%(x,r.choice(['add','sub','mul','div','rem']),y),'%s.saturating_%s(%s)'%(x,r.choice(['add','sub','mul','div']),y),
         '%s.pow(%s)'%(x,r.choice(['bb(0)','bb(1)','bb(2)','bb(3)','bb(9)','2','3'])),'%s.%s_euclid(%s)'%(x,r.choice(['div','rem']),y),'%s.abs_diff(%s)'%(x,y),
         '(0..3u8).map(|_| %s).try_fold(%s, |a, b| a.checked_add(b))'%(x,y),'std::iter::successors(Some(%s), |a| Some(%s(*a, %s))).nth(2)'%(x,p,y),'(%s..=%s).step_by(3).take(3).last()'%(x,y) if b!=128 else '0','%s.isqrt()'%x if not sg else '%s.signum()'%x]
        if sg: L+=['Neg::neg(%s)'%x,'Neg::neg(&%s)'%x,'%s.abs()'%x,'Some(%s).map(Neg::neg)'%x,'[%s].iter().map(|a| a.abs()).max()'%x,'NonZero::new(%s).map(|a| -a)'%x,'NonZero::new(%s).map(|a| a.abs())'%x,'-Wrapping(%s)'%x,'%s.wrapping_neg()'%x,'%s.wrapping_abs()'%x,'%s.unsigned_abs()'%x,'Some(%s).map_or(1, i%s::neg)'%(x,b or 'size'),'%s.checked_neg()'%x]
        else: L+=['%s.next_power_of_two()'%x,'%s.div_ceil(%s)'%(x,y),'%s.next_multiple_of(%s)'%(x,y),'%s.checked_next_multiple_of(%s)'%(x,y)]
        out.append('    t(%d, || %s);'%(i,r.choice(L)))
    return '''#![allow(warnings)]
use std::{ops::*, num::*, hint::black_box as bb, fmt::Debug, panic::*};
fn gen<T: Copy + Add<Output = T> + Mul<Output = T>>(a: T, b: T) -> T { [a, b].iter().map(|x| *x + b).fold(a, |x, y| x * y) }
fn gen2<T: Copy>(a: &[T], f: impl Fn(T, T) -> T) -> Option<T> { let mut i = a.iter().copied(); let x = i.next()?; Some(i.fold(x, f)) }
fn t<R: Debug>(n: u32, f: impl FnOnce() -> R) {
    match catch_unwind(AssertUnwindSafe(f)) { Ok(r) => println!("{n} {r:?}"), Err(e) => println!("{n} panic: {}", e.downcast_ref::<String>().cloned().or(e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default()) }
}
fn main() {
    set_hook(Box::new(|_| {}));
%s
}
'''%'\n'.join(out)
def go(c, t=120):
    try: return subprocess.run(c, capture_output=True, text=True, timeout=t)
    except subprocess.TimeoutExpired: return subprocess.CompletedProcess(c, 124, '', 'timeout')
def one(s):
    o = SETS[s % len(SETS)]; b = f'{D}/c{s}'; text = prog(s); open(b + '.rs', 'w').write(text)
    how = ['--edition', '2021', '-C', 'panic=unwind', *o.split(), b + '.rs', '-o']
    r = go(['rustc', '-Awarnings', *how, b + '.r'])
    if r.returncode: return f'seed {s}: rustc: {r.stderr[:300]}'
    m = go([a.cc, *a.cc_args.split(), *how, b + '.d'])
    if m.returncode: return f'seed {s} [{o}]: {m.stderr[:300]}'
    x, y = go([b + '.r'], 20), go([b + '.d'], 20)
    # `pow` of our own core says what fails in it.
    same = lambda t: t.replace('to exponentiate with', 'to multiply with').split('\n')
    if (x.returncode, same(x.stdout)) == (y.returncode, same(y.stdout)):
        for e in ('.rs', '.r', '.d'): os.unlink(b + e)
        return
    l = [(p, q) for p, q in zip(same(x.stdout), same(y.stdout)) if p != q]; src = {l.split(',')[0].strip()[2:]: l.strip() for l in text.split('\n') if l.startswith('    t(')}
    return f'seed {s} [{o}]: {len(l)} lines differ, exit {x.returncode} and {y.returncode}' + ''.join(f'\n  {src.get(p.split(" ")[0], "?")}: rustc `{p[:70]}`, derust `{q[:70]}`' for p, q in l[:3])
with ThreadPoolExecutor(a.j) as ex: bad = [x for x in ex.map(one, range(a.s, a.s + a.n)) if x]
for x in bad[:10]: print(x)
print(f'{a.n - len(bad)} programs ok, {len(bad)} bad' + (f' (in {D})' if bad else '')); sys.exit(bool(bad))
