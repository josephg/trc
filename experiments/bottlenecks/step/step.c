// Exact instruction counts per address for an UNMODIFIED program, without privileges.
//   clang -O2 -dynamiclib -o step.dylib step.c
//   STEP_OUT=counts.txt DYLD_INSERT_LIBRARIES=./step.dylib prog args..
// Single-steps the first thread the program creates (core compiles on one) through Mach exceptions the process
// handles itself, so no task port of another process is involved. ~3 us per instruction.
// Output: "slide <hex>" then "<image offset or address hex> <count> <taken-to count>" per address.
#include <mach/mach.h>
#include <mach-o/dyld.h>
#include <mach-o/getsect.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
typedef void (*hook_t)(unsigned int, pthread_t, void *, size_t);
extern hook_t pthread_introspection_hook_install(hook_t);
static mach_port_t port; static hook_t prev; static _Atomic int up; static _Atomic int state; // 0 idle, 1 wanted, 2 stepping, 3 done
static mach_port_t target; static uint64_t base, tsize; static uint32_t *cnt, *ent;
#define H (1u << 20)
static uint64_t okey[H]; static uint64_t ocnt[H]; static uint64_t total;
#pragma pack(4)
typedef struct { mach_msg_header_t h; NDR_record_t ndr; int exc; mach_msg_type_number_t ncode; int64_t code[2]; int flavor; mach_msg_type_number_t n; uint32_t st[224]; mach_msg_trailer_t t; char pad[256]; } Req;
typedef struct { mach_msg_header_t h; NDR_record_t ndr; kern_return_t ret; int flavor; mach_msg_type_number_t n; uint32_t st[224]; } Rep;
#pragma pack()
static void ss(int on) { arm_debug_state64_t d; mach_msg_type_number_t n = ARM_DEBUG_STATE64_COUNT; memset(&d, 0, sizeof d); thread_get_state(target, ARM_DEBUG_STATE64, (thread_state_t)&d, &n);
  if (on) d.__mdscr_el1 |= 1; else d.__mdscr_el1 &= ~1ull; kern_return_t r = thread_set_state(target, ARM_DEBUG_STATE64, (thread_state_t)&d, ARM_DEBUG_STATE64_COUNT); if (r) { fprintf(stderr, "step: set debug state: %s\n", mach_error_string(r)); exit(3); } }
static void *serve(void *x) {
  atomic_fetch_add(&up, 1);
  static Req q; static Rep p; uint64_t last = 0; int have = 0;
  for (;;) {
    mach_msg_return_t r = have ? mach_msg(&p.h, MACH_SEND_MSG | MACH_RCV_MSG, p.h.msgh_size, sizeof q, port, MACH_MSG_TIMEOUT_NONE, 0) : mach_msg(&q.h, MACH_RCV_MSG, 0, sizeof q, port, 0, 0);
    if (r) { fprintf(stderr, "step: mach_msg %x\n", r); exit(3); }
    if (have) memcpy(&q, &p, sizeof q); // combined call receives into the send buffer
    uint64_t pc; memcpy(&pc, (char *)q.st + 256, 8); total++;
    if (pc - base < tsize) { cnt[(pc - base) >> 2]++; if (pc != last + 4) ent[(pc - base) >> 2]++; }
    else { uint32_t i = (uint32_t)((pc >> 2) * 0x9E3779B1u) >> 12; while (okey[i] && okey[i] != pc) i = (i + 1) & (H - 1); okey[i] = pc; ocnt[i]++; }
    last = pc;
    // The kernel clears the step bit on every step.
    if (atomic_load(&state) != 3) { static arm_debug_state64_t d; d.__mdscr_el1 = 1; thread_set_state(target, ARM_DEBUG_STATE64, (thread_state_t)&d, ARM_DEBUG_STATE64_COUNT); }
    mach_msg_header_t h = q.h; int fl = q.flavor; uint32_t n = q.n; static uint32_t st[224]; memcpy(st, q.st, n * 4);
    p.h.msgh_bits = MACH_MSGH_BITS(MACH_MSGH_BITS_REMOTE(h.msgh_bits), 0); p.h.msgh_remote_port = h.msgh_remote_port; p.h.msgh_local_port = MACH_PORT_NULL; p.h.msgh_id = h.msgh_id + 100; p.h.msgh_voucher_port = 0;
    p.ndr = NDR_record; p.ret = 0; p.flavor = fl; p.n = n; memcpy(p.st, st, n * 4); p.h.msgh_size = (mach_msg_size_t)((char *)&p.st[n] - (char *)&p); have = 1;
  }
}
static void *arm(void *x) { atomic_fetch_add(&up, 1); while (atomic_load(&state) != 1) sched_yield(); ss(1); atomic_store(&state, 2); return 0; }
static void hook(unsigned int ev, pthread_t t, void *a, size_t n) {
  static _Atomic int used; static _Thread_local int mine;
  // Event 2 = START, 3 = TERMINATE; both run on the thread concerned.
  if (ev == 2 && atomic_load(&state) == 0 && !atomic_exchange(&used, 1)) {
    mine = 1; target = mach_thread_self();
    kern_return_t r = thread_set_exception_ports(target, EXC_MASK_BREAKPOINT, port, EXCEPTION_STATE | MACH_EXCEPTION_CODES, ARM_THREAD_STATE64);
    if (r) { fprintf(stderr, "step: exception ports: %s\n", mach_error_string(r)); exit(3); }
    atomic_store(&state, 1); while (atomic_load(&state) != 2) ;
  } else if (ev == 3 && mine) { atomic_store(&state, 3); }
  if (prev) prev(ev, t, a, n);
}
__attribute__((destructor)) static void fini(void) {
  const char *o = getenv("STEP_OUT"); if (!o) return; FILE *f = fopen(o, "w"); fprintf(f, "base %llx total %llu\n", base, total);
  for (uint64_t i = 0; i < tsize / 4; i++) if (cnt[i]) fprintf(f, "%llx %u %u\n", i * 4, cnt[i], ent[i]);
  for (uint32_t i = 0; i < H; i++) if (okey[i]) fprintf(f, "L%llx %llu 0\n", okey[i], ocnt[i]);
  fclose(f);
}
__attribute__((constructor)) static void init(void) {
  if (!getenv("STEP_OUT")) return;
  const struct mach_header_64 *m = 0; for (uint32_t i = 0; i < _dyld_image_count(); i++) { m = (const void *)_dyld_get_image_header(i); if (m->filetype == MH_EXECUTE) break; } // an inserted library comes first
  unsigned long n; getsegmentdata(m, "__TEXT", &n); base = (uint64_t)m; tsize = n; cnt = calloc(tsize / 4, 4); ent = calloc(tsize / 4, 4);
  mach_port_allocate(mach_task_self(), MACH_PORT_RIGHT_RECEIVE, &port); mach_port_insert_right(mach_task_self(), port, port, MACH_MSG_TYPE_MAKE_SEND);
  pthread_t a, b; pthread_create(&a, 0, serve, 0); pthread_create(&b, 0, arm, 0);
  while (atomic_load(&up) != 2) sched_yield(); // their own START events must not reach the hook
  prev = pthread_introspection_hook_install(hook);
}
