// Trial for docs/design/unwind.md, arm64 macOS: cleanup run by the personality fn from a table, no landing pad but that of rt_try.
// cc -O1 demo.c demo.s -o demo && ./demo; ./demo bad; ./demo cabi; ./demo none
#include <unwind.h>
#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <string.h>
typedef struct { uint32_t pc, node; } Site;               // pc of the return address - start; node + 1
typedef struct { void (*glue)(void*); int8_t reg; int32_t off, flag; uint32_t up; } Node; // reg: 31 = sp, else callee-saved
typedef struct { uint32_t kind, n; const Site *s; const Node *d; } Lsda; // 0 cleanup, 1 try, 2 terminate, 3 terminate for cleanup
extern const uint32_t offs[3];
extern void rt_drop(void(*)(void*), void*);
extern int rt_try(void(*)(void*), void*, void**);
_Unwind_Reason_Code pers(int v, _Unwind_Action a, _Unwind_Exception_Class c, struct _Unwind_Exception *e, struct _Unwind_Context *x) {
  const Lsda *l = (void*)_Unwind_GetLanguageSpecificData(x);
  if (!l) return _URC_CONTINUE_UNWIND;
  if (a & _UA_SEARCH_PHASE) return l->kind ? _URC_HANDLER_FOUND : _URC_CONTINUE_UNWIND;
  if (l->kind == 1) { _Unwind_SetGR(x, 0, (uintptr_t)e); _Unwind_SetIP(x, _Unwind_GetRegionStart(x)+offs[2]); return _URC_INSTALL_CONTEXT; }
  if (l->kind > 1) { fflush(stdout); printf(l->kind == 2 ? "panic in a function that cannot unwind\n" : "panic in a destructor during cleanup\n"); exit(0); }
  uint32_t pc = _Unwind_GetIP(x) - _Unwind_GetRegionStart(x);
  for (uint32_t i = 0; i < l->n; i++) if (l->s[i].pc == pc) for (uint32_t k = l->s[i].node; k; k = l->d[k-1].up) {
    const Node *d = &l->d[k-1]; uintptr_t sp = _Unwind_GetCFA(x);
    if (d->flag >= 0 && !*(uint8_t*)(sp + d->flag)) continue;
    rt_drop(d->glue, (void*)((d->reg == 31 ? sp : _Unwind_GetGR(x, d->reg)) + d->off));
  }
  return _URC_CONTINUE_UNWIND;
}
static void xclean(_Unwind_Reason_Code r, struct _Unwind_Exception *e) { free(e); }
void raise_(int n) { struct { struct _Unwind_Exception e; int n; } *p = calloc(1, 64); p->e.exception_class = 0x1234; p->e.exception_cleanup = xclean; p->n = n; int r = _Unwind_RaiseException(&p->e); printf("not caught %d\n", r); exit(0); }
static int num(void *e) { int n = *(int*)((char*)e + sizeof(struct _Unwind_Exception)); free(e); return n; }
void say(void *p) { printf("drop %d\n", *(int*)p); }
void nest1(void *p) { raise_(77); }
void nest(void *p) { void *e; int r = rt_try(nest1, 0, &e); printf("drop %d, caught inside %d: %d\n", *(int*)p, r, r ? num(e) : -1); }
int bad; void maybe(void *p) { printf("drop %d\n", *(int*)p); if (bad) raise_(5); }
extern void outer(void*); extern void cabi(void*);

int cba[1];
void leafpanic(void) { raise_(42); }
Site so[1]; Node no[2] = {{say,31,8,-1,0},{nest,31,16,24,1}}; Lsda lo = {0,1,so,no};
Site sm[1]; Node nm[2] = {{maybe,20,0,-1,0},{say,31,8,28,1}}; Lsda lm = {0,1,sm,nm};
Lsda lt = {1}, lx = {2}, ld = {3};
int main(int n, char **v) {
  so[0] = (Site){offs[0], 2}; sm[0] = (Site){offs[1], 2};
  setvbuf(stdout, 0, _IONBF, 0);
  for (int k = 0; k < 2; k++) { void *e; int r = rt_try(outer, 0, &e); printf("caught %d: %d\n", r, r ? num(e) : -1); }
  if (n > 1 && !strcmp(v[1], "bad")) { bad = 1; void *e; rt_try(outer, 0, &e); }
  if (n > 1 && !strcmp(v[1], "cabi")) { void *e; rt_try(cabi, 0, &e); }
  if (n > 1 && !strcmp(v[1], "none")) outer(0);
}
