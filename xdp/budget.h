#pragma once
#include <linux/bpf.h>

struct budget {
    struct bpf_spin_lock lock;
    __u32 limit;
    __u64 second;
    __u64 used;
    __u64 excess;
    __u32 enforce;
};
