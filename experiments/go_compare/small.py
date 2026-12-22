import subprocess,re,os,time
S=os.path.dirname(os.path.abspath(__file__)); D="/Users/seph/src/derust/core/target/release/derust"
G=subprocess.run(["go","env","GOTOOLDIR"],capture_output=True,text=True).stdout.strip()+"/compile"
def go(*f): return [G,"-c=1",*f,"-p","main","-o","p.go.o","p.go"]
for n in (100,1000):
    d=f"{S}/n{n}"; os.makedirs(d,exist_ok=True); subprocess.run(["python3",S+"/gen.py",str(n),d],check=True); os.chdir(d)
    lines=sum(1 for _ in open("p.go"))
    R={"core -j1, to executable":([D,"p.rs","-o","p.out","-j","1"],{}),"go -N -l":(go("-N","-l"),{"GOMAXPROCS":"1"}),"go default":(go(),{"GOMAXPROCS":"1"}),"clang -O0 -c":(["clang","-w","-O0","-c","p.c","-o","p.c.o"],{})}
    open("e.go","w").write("package main\nfunc main() {}\n"); open("e.c","w").write("int main(void){return 0;}\n"); open("e.rs","w").write("fn main() {}\n")
    empty={"core":[D,"e.rs","-o","e.out","-j","1"],"go":[G,"-c=1","-N","-l","-p","main","-o","e.o","e.go"],"clang":["clang","-w","-O0","-c","e.c","-o","ec.o"]}
    def t(c,e={}):
        b=9
        for _ in range(9 if n==100 else 5):
            a=time.perf_counter(); r=subprocess.run(c,env={**os.environ,**e},capture_output=True); assert r.returncode==0,r.stderr[-300:]; b=min(b,time.perf_counter()-a)
        return b*1e3
    em={k:t(c,{"GOMAXPROCS":"1"}) for k,c in empty.items()}
    print(n,"fns",lines,"lines; empty program ms",{k:round(v,1) for k,v in em.items()})
    for k,(c,e) in R.items():
        x=t(c,e); y=x-em[k.split()[0]]; print(f"  {k:26s} {x:8.1f} ms total, {y:8.1f} ms above empty, {lines/y/1e3:.3f} Mlines/s")
