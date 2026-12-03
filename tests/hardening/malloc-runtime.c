// Allocates 64 MB in 128-byte blocks, frees them all, and prints phys_footprint before and
// after. With MallocSpaceEfficient=1 libmalloc returns the freed pages, so "after" is far lower
// (ADR-0054, #562). Built and signed by malloc-runtime.sh.
#include <mach/mach.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static double footprint_mb(void) {
  task_vm_info_data_t info;
  mach_msg_type_number_t count = TASK_VM_INFO_COUNT;
  if (task_info(mach_task_self(), TASK_VM_INFO, (task_info_t)&info, &count) != KERN_SUCCESS) {
    return -1;
  }
  return info.phys_footprint / 1e6;
}

int main(void) {
  enum { N = 1 << 19 };
  static void *blocks[N];
  for (int i = 0; i < N; i++) {
    blocks[i] = malloc(128);
    if (blocks[i] == NULL) {
      return 1;
    }
    memset(blocks[i], 1, 128);
  }
  double full = footprint_mb();
  for (int i = 0; i < N; i++) {
    free(blocks[i]);
  }
  printf("full %.2f MB  after free %.2f MB\n", full, footprint_mb());
  return 0;
}
