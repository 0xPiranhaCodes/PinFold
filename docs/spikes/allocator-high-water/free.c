// What macOS's allocator does with 8 MB of 2 KiB blocks once they are all freed: the
// footprint after the free, after malloc_zone_pressure_relief and after a wait.
//
//   cc -O2 docs/spikes/allocator-high-water/free.c -o /tmp/free && /tmp/free 5
//   MallocSpaceEfficient=1 /tmp/free 5
#include <libproc.h>
#include <malloc/malloc.h>
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>

static long footprint_kib(void) {
    struct rusage_info_v4 info;
    if (proc_pid_rusage(getpid(), RUSAGE_INFO_V4, (rusage_info_t *)&info) != 0) {
        perror("proc_pid_rusage");
        exit(1);
    }
    return (long)(info.ri_phys_footprint / 1024);
}

int main(int argc, char **argv) {
    enum { BLOCKS = 4000, SIZE = 2048 };
    static void *blocks[BLOCKS];
    unsigned wait = argc > 1 ? (unsigned)atoi(argv[1]) : 5;
    printf("start              %6ld KiB\n", footprint_kib());
    for (int i = 0; i < BLOCKS; i++) {
        blocks[i] = malloc(SIZE);
        if (blocks[i] == NULL) {
            perror("malloc");
            return 1;
        }
        for (int j = 0; j < SIZE; j += 64) ((char *)blocks[i])[j] = 1;
    }
    printf("allocated          %6ld KiB\n", footprint_kib());
    for (int i = 0; i < BLOCKS; i++) free(blocks[i]);
    printf("freed              %6ld KiB\n", footprint_kib());
    size_t relieved = malloc_zone_pressure_relief(NULL, 0);
    printf("pressure relief    %6ld KiB (it returned %zu bytes)\n", footprint_kib(), relieved);
    sleep(wait);
    printf("after %2u s         %6ld KiB\n", wait, footprint_kib());
    return 0;
}
