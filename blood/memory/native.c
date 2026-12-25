#define _GNU_SOURCE
#include <malloc.h>
#include <pthread.h>
#include <stdint.h>
#include <sys/mman.h>
#include <sys/prctl.h>
#include <unistd.h>

enum { SHARED_HEAPS = 2, PAGES_IN_USE = 2 };

void openhome_share_heaps_without_huge_pages(void) {
    prctl(PR_SET_THP_DISABLE, 1, 0, 0, 0);
    mallopt(M_ARENA_MAX, SHARED_HEAPS);
}

static void give_back_stack(void) {
    pthread_attr_t attributes;
    void *lowest;
    size_t size;
    if (pthread_getattr_np(pthread_self(), &attributes) != 0) return;
    int unknown = pthread_attr_getstack(&attributes, &lowest, &size);
    pthread_attr_destroy(&attributes);
    uintptr_t page = (uintptr_t)sysconf(_SC_PAGESIZE);
    uintptr_t from = (uintptr_t)lowest;
    uintptr_t to = ((uintptr_t)__builtin_frame_address(0) & ~(page - 1)) - PAGES_IN_USE * page;
    if (!unknown && from < to && to < from + size) madvise(lowest, to - from, MADV_DONTNEED);
}

void openhome_give_back_memory(void) {
    give_back_stack();
    malloc_trim(0);
}
