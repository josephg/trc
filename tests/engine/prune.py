import re,sys
B='/scratch/dbdesign/'; o=open(B+'tmp/one.log').read(); n=0
for m in set(re.findall(r'unresolved import `crate::(\w+)`\n\s*--> (\S+?):(\d+):',o)):
    l=open(m[1]).read().split('\n'); i=int(m[2])-1
    if l[i].startswith('#[allow(unused_imports)] pub use crate::'+m[0]): l[i]=''; n+=1; open(m[1],'w').write('\n'.join(l))
l=set(re.findall(r'cannot explicitly borrow within an implicitly-borrowing pattern\n\s*--> (\S+?):(\d+):(\d+)',o))
for f,a,c in sorted(l,key=lambda x:(x[0],int(x[1]),-int(x[2]))):
    t=open(f).read().split('\n'); a,c=int(a)-1,int(c)-1; x=t[a]
    y=re.sub(r'^ref (mut )?','',x[c:]) if x[c:].startswith('ref ') else x[c:]; t[a]=x[:c]+y; n+=y!=x[c:]; open(f,'w').write('\n'.join(t))
print('pruned',n)
