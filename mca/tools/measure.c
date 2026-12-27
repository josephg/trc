/* Measures how many cycles the rounds of loops take on this machine (Linux, x86-64).

   Reads lines `NAME COUNTER HEX` from standard input: the bytes of a loop that ends by itself once the register with the
   number COUNTER is 0. Prints `NAME CYCLES`, or `NAME failed WHY`.

   As BHive does (Chen et al., "BHive: A Benchmark Suite and Measurement Framework for Validating x86-64 Basic Block
   Performance Models", IISWC 2019; only the idea is from there), any address that a loop uses is mapped when it is first
   touched. But not all to one page of memory: the first cache of AMD's processors guesses by the address in the program where
   data is, and one place with many addresses is slow for them. So there are few rounds, for all of it to stay in the first cache.

   Build: cc -O2 -march=native -o measure measure.c */
#define _GNU_SOURCE
#include <errno.h>
#include <linux/perf_event.h>
#include <setjmp.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/syscall.h>
#include <sys/time.h>
#include <sys/ucontext.h>
#include <unistd.h>

#ifndef ROUNDS
#define ROUNDS 100
#endif
enum { PAGE = 4096, REPEATS = 400, MAPS = 24, CODE = 1 << 16 };

static void *mapped[MAPS];
static int maps; /* A loop that touches more pages than MAPS does not stay in the first cache, and fails. */
static sigjmp_buf failed;
static uint8_t *code;
static struct perf_event_mmap_page *counter;

/* Where the registers point at first: far apart, and at different places of a page, no two of them a multiple of 1,024 bytes
   apart: then a read seems to depend on a write (Agner Fog, microarchitecture.pdf, 24.16). */
static uint64_t start_of(int reg) { return 0x100000000ull + reg * 0x10000000ull + (reg % 4) * 4096 + reg * 320; }

/* What is in memory: each number points at one of 16 places on pages of their own. So a loop that follows pointers has few of them. */
static uint64_t pointer_at(uint64_t *place) { return 0x300000000ull + ((uint64_t)place >> 3) % 16 * (4096 + 64); }

static int map_at(uint64_t address) {
    uint64_t *at = (uint64_t *)(address & ~(uint64_t)(PAGE - 1));
    if (maps == MAPS || address < 65536 || address >> 47) return 0;
    if (mmap(at, PAGE, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS | MAP_FIXED_NOREPLACE, -1, 0) != at) return 0;
    for (int n = 0; n < PAGE / 8; n++) at[n] = pointer_at(at + n);
    mapped[maps++] = at;
    return 1;
}

static void on_signal(int number, siginfo_t *info, void *context) {
    (void)context;
    if (number == SIGSEGV && info->si_code == SEGV_MAPERR && map_at((uint64_t)info->si_addr)) return;
    siglongjmp(failed, number);
}

static uint64_t cycles(void) {
    uint32_t low, high, sequence;
    uint64_t sum;
    do {
        sequence = counter->lock;
        __asm__ volatile("" ::: "memory");
        __asm__ volatile("lfence; rdpmc; lfence" : "=a"(low), "=d"(high) : "c"(counter->index - 1));
        int unused = 64 - counter->pmc_width;
        sum = counter->offset + ((int64_t)((((uint64_t)high << 32) | low) << unused) >> unused);
        __asm__ volatile("" ::: "memory");
    } while (counter->lock != sequence || !counter->index);
    return sum;
}

static uint8_t *put(uint8_t *at, const void *bytes, size_t size) {
    memcpy(at, bytes, size);
    return at + size;
}

/* A function that sets all registers, runs the loop, and gives them back. */
static uint64_t *assemble(const uint8_t *loop, size_t size, int count_in) {
    static const uint8_t save[] = {0x53, 0x55, 0x41, 0x54, 0x41, 0x55, 0x41, 0x56, 0x41, 0x57}; /* push rbx .. r15 */
    static const uint8_t restore[] = {0x41, 0x5f, 0x41, 0x5e, 0x41, 0x5d, 0x41, 0x5c, 0x5d, 0x5b};
    uint64_t *stack = (uint64_t *)(code + CODE - 64);
    uint8_t *at = put(code, save, sizeof save);
    at = put(at, "\x48\x89\x25", 3); /* mov [rip + x], rsp */
    int32_t offset = (int32_t)((uint8_t *)stack - (at + 4));
    at = put(at, &offset, 4);
    uint64_t *rounds = NULL;
    for (int n = 0; n < 16; n++) { /* vpxor xmm, xmm, xmm */
        uint8_t zero[] = {0xc4, n < 8 ? 0xc1 | 0x20 : 0x41, (~n & 15) << 3 | 1, 0xef, 0xc0 | (n & 7) << 3 | (n & 7)};
        at = put(at, zero, sizeof zero);
    }
    at = put(at, "\xc5\xf8\x77", 3); /* vzeroupper */
    for (int n = 0; n < 16; n++) { /* movabs reg, imm64 */
        uint8_t move[] = {0x48 | n >> 3, 0xb8 | (n & 7)};
        uint64_t value = start_of(n);
        at = put(at, move, 2);
        if (n == count_in) rounds = (uint64_t *)at;
        at = put(at, &value, 8);
    }
    while ((uintptr_t)at % 64) *at++ = 0x90;
    at = put(at, loop, size);
    at = put(at, "\x48\x8b\x25", 3); /* mov rsp, [rip + x] */
    offset = (int32_t)((uint8_t *)stack - (at + 4));
    at = put(at, &offset, 4);
    at = put(at, "\xc5\xf8\x77\xfc", 4); /* vzeroupper, cld */
    at = put(at, restore, sizeof restore);
    *at = 0xc3;
    return rounds;
}

static uint64_t once(uint64_t *place, uint64_t rounds) {
    memcpy(place, &rounds, 8);
    uint64_t before = cycles();
    ((void (*)(void))code)();
    return cycles() - before;
}

int main(void) {
    code = mmap(NULL, CODE, PROT_READ | PROT_WRITE | PROT_EXEC, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    struct perf_event_attr what = {.type = PERF_TYPE_HARDWARE, .size = sizeof what, .config = PERF_COUNT_HW_CPU_CYCLES, .exclude_kernel = 1, .exclude_hv = 1};
    int event = (int)syscall(SYS_perf_event_open, &what, 0, -1, -1, 0);
    if (event < 0) return perror("perf_event_open"), 1;
    counter = mmap(NULL, 4096, PROT_READ, MAP_SHARED, event, 0);
    if (counter == MAP_FAILED || !counter->cap_user_rdpmc) return fputs("no rdpmc\n", stderr), 1;
    stack_t other = {.ss_sp = malloc(1 << 16), .ss_size = 1 << 16};
    sigaltstack(&other, NULL);
    struct sigaction action = {.sa_sigaction = on_signal, .sa_flags = SA_SIGINFO | SA_ONSTACK | SA_NODEFER};
    int signals[] = {SIGSEGV, SIGBUS, SIGILL, SIGFPE, SIGTRAP, SIGALRM};
    for (size_t n = 0; n < sizeof signals / sizeof *signals; n++) sigaction(signals[n], &action, NULL);
    uint32_t mxcsr = 0x9fc0; /* no exceptions, denormals are 0 */
    __asm__ volatile("ldmxcsr %0" : : "m"(mxcsr));
    static char name[4096], hex[65536];
    int count_in;
    while (scanf("%4095s %d %65535s", name, &count_in, hex) == 3) {
        static uint8_t loop[32768];
        size_t size = strlen(hex) / 2;
        for (size_t n = 0; n < size; n++) sscanf(hex + 2 * n, "%2hhx", loop + n);
        uint64_t best[2] = {UINT64_MAX, UINT64_MAX};
        int why = sigsetjmp(failed, 1);
        if (why) {
            printf("%s failed %s\n", name, strsignal(why));
        } else {
            struct itimerval limit = {.it_value = {.tv_sec = 1}};
            setitimer(ITIMER_REAL, &limit, NULL);
            uint64_t *place = assemble(loop, size, count_in);
            for (int n = 0; n < REPEATS; n++)
                for (int twice = 0; twice < 2; twice++) {
                    uint64_t took = once(place, ROUNDS << twice);
                    if (took < best[twice]) best[twice] = took;
                }
            printf("%s %.3f\n", name, (double)(best[1] - best[0]) / ROUNDS);
        }
        struct itimerval none = {0};
        setitimer(ITIMER_REAL, &none, NULL);
        while (maps) munmap(mapped[--maps], PAGE);
        fflush(stdout);
    }
    return 0;
}
