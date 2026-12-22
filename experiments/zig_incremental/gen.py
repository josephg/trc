#!/usr/bin/env python3
"""gen.py FUNCTIONS OUT_DIR [FILES] : one synthetic program in Zig and in Mini, same functions and names.
Statement mix of experiments/go_compare/gen.py, with changes that Zig and a run-time check need:
 - every function is called from main and the results are xor-ed into a printed checksum (Zig skips unreferenced code);
 - calls go only to functions i%4==0, which make no calls, so running takes linear time;
 - every 10th function uses struct S0 ("widely used type"), every 20th also calls hot(v, n) ("widely used signature");
 - each function ends by using its parameters (Zig rejects unused ones).
FILES>1 splits the Zig functions over m0.zig.. (main.zig imports them); structs live in types.zig. The Mini version is one file."""
import random,sys,os
N=int(sys.argv[1]); out=sys.argv[2]; K=int(sys.argv[3]) if len(sys.argv)>3 else 1
r=random.Random(5); os.makedirs(out,exist_ok=True)
ns=max(2,N//10); per=(N+K-1)//K
fileof=lambda i:i//per
S='' if K==1 else 't.'
R='extern "C" { fn putchar(c: i32) -> i32; }\nfn put(n: u64) {\n    if n > 9 { put(n / 10); }\n    unsafe { putchar(48 + (n % 10) as i32); }\n}'.split("\n"); types=[]
for s in range(ns):
    R.append(f"struct S{s} {{ a: i64, b: i64, c: i32, d: u32 }}")
    types.append(f"pub const S{s} = struct {{ a: i64, b: i64, c: i32, d: u32 }};")
hot_r=["fn hot(v: i64, n: i64) -> i64 {","    v ^ n","}",""]; hot_z=["pub fn hot(v: i64, n: i64) i64 {","    return v ^ n;","}",""]
R+=hot_r; owner=[]; F=[[] for _ in range(K)]; used=[set() for _ in range(K)]
for i in range(N):
    s=0 if i%10==0 else r.randrange(1,ns); f=fileof(i); m=[]; z=[]
    m.append(f"fn work_{i}(p: &mut S{s}, x: i64, n: i64) -> i64 {{"); z.append(f"pub fn work_{i}(p: *{S}S{s}, x: i64, n: i64) i64 {{")
    def both(l): m.append(l); z.append(l)
    def st(ind,vs,depth):
        k=r.randrange(8); v=r.choice(vs); w=r.choice(vs); n=r.randrange(1,900); t="    "*ind
        if k<=1: both(f"{t}total = total + ({v} & {n}) * {n%7+1} - {w};")
        elif k==2: both(f"{t}p.a = p.a ^ ({v} + {n});")
        elif k==3:
            m.append(f"{t}if {v} > {n} && p.b < {w} {{"); z.append(f"{t}if ({v} > {n} and p.b < {w}) {{")
            if depth<2: st(ind+1,vs,depth+1)
            both(f"{t}    p.b = {v} - {n};"); both(f"{t}}} else {{"); both(f"{t}    total = total ^ {n};"); both(f"{t}}}")
        elif k==4 and depth<2:
            iv=f"i{ind}_{len(m)}"
            m.append(f"{t}let mut {iv}: i64 = 0;"); z.append(f"{t}var {iv}: i64 = 0;")
            m.append(f"{t}while {iv} < n {{"); z.append(f"{t}while ({iv} < n) {{")
            st(ind+1,vs+[iv],depth+1)
            both(f"{t}    {iv} = {iv} + 1;"); both(f"{t}}}")
        elif k==5 and i>20 and i%4:
            j=r.randrange(max(0,i-400),i)&~3; sj=owner[j]; q=f"q{len(m)}"; g=fileof(j)
            if g!=f: used[f].add(g)
            c='' if g==f else f"m{g}."
            m.append(f"{t}let mut {q} = S{sj} {{ a: {v}, b: {w}, c: {n}, d: 1 }};"); z.append(f"{t}var {q}: {S}S{sj} = .{{ .a = {v}, .b = {w}, .c = {n}, .d = 1 }};")
            m.append(f"{t}total = total + work_{j}(&mut {q}, {w}, 0) + {q}.b;"); z.append(f"{t}total = total + {c}work_{j}(&{q}, {w}, 0) + {q}.b;")
        else: both(f"{t}total = total | (({v} >> {n%31}) + p.a);")
    m.append("    let mut total: i64 = x;"); z.append("    var total: i64 = x;")
    owner.append(s)
    for _ in range(r.randrange(4,16)): st(1,['x','n','total'],0)
    if i%20==7: m.append(f"    total = hot(total, {i});"); z.append(f"    total = {S}hot(total, {i});")
    both("    total = total ^ (p.a + n);")
    m.append("    total"); z.append("    return total;"); both("}"); both("")
    R+=m; F[f]+=z
B=(N+99)//100; calls=[]
for k in range(B): # one driver per 100 functions, in the file of the first of them
    m=[f"fn run_{k}(x: i64) -> i64 {{","    let mut c: i64 = 0;"]; z=[f"pub fn run_{k}(x: i64) i64 {{","    var c: i64 = 0;"]; f=fileof(k*100)
    calls.append(f"{'' if K==1 else f'm{f}.'}run_{k}({k+1})")
    for i in range(k*100,min(N,(k+1)*100)):
        s=owner[i]; g=fileof(i); assert g==f,"file size must be a multiple of 100 functions"
        m+=[f"    let mut s{i} = S{s} {{ a: x, b: 2, c: 3, d: 4 }};",f"    c = c ^ work_{i}(&mut s{i}, x + {i%50}, 1);"]
        z+=[f"    var s{i}: {S}S{s} = .{{ .a = x, .b = 2, .c = 3, .d = 4 }};",f"    c = c ^ work_{i}(&s{i}, x + {i%50}, 1);"]
    m+=["    c","}",""]; z+=["    return c;","}",""]; R+=m; F[f]+=z
R+=["fn main() {","    let mut c: i64 = 0;"]+[f"    c = c ^ run_{k}({k+1});" for k in range(B)]+['    if c < 0 { unsafe { putchar(45); } put((c as u64).wrapping_neg()); } else { put(c as u64); }',"    unsafe { putchar(10); }","}"]
Z=["pub fn main() void {","    var c: i64 = 0;"]+[f"    c = c ^ {c};" for c in calls]+['    std.debug.print("{d}\\n", .{c});',"}"]
head=['const std = @import("std");']
def w(n,l): open(f"{out}/{n}","w").write("\n".join(l)+"\n")
if K==1: w("main.zig",head+types+hot_z+F[0]+Z)
else:
    w("types.zig",types+hot_z); w("main.zig",head+[f'const m{k} = @import("m{k}.zig");' for k in range(K)]+Z)
    for k in range(K): w(f"m{k}.zig",['const t = @import("types.zig");']+[f'const m{g} = @import("m{g}.zig");' for g in sorted(used[k])]+F[k])
w("p.rs",R)
