#include <arpa/inet.h>
#include <bpf/bpf.h>
#include <bpf/libbpf.h>
#include <errno.h>
#include <net/if.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include "budget.h"

static volatile sig_atomic_t stopped;

static void stop(int sig)
{
    (void)sig;
    stopped = 1;
}

static unsigned number(const char *text, unsigned max)
{
    char *end;
    errno = 0;
    unsigned long n = strtoul(text, &end, 10);
    if (errno || *end || !n || n > max) {
        fprintf(stderr, "Invalid port or packet budget: %s\n", text);
        exit(2);
    }
    return n;
}

int main(int argc, char **argv)
{
    if (argc < 7 || (argc - 4) % 3 || argc > 4 + 64 * 3 ||
        (strcmp(argv[3], "observe") && strcmp(argv[3], "enforce"))) {
        fprintf(stderr, "usage: portweir-xdp OBJECT INTERFACE observe|enforce (tcp|udp PORT PPS)...\n");
        return 2;
    }
    unsigned index = if_nametoindex(argv[2]);
    if (!index) {
        perror("interface");
        return 1;
    }
    struct bpf_object *obj = bpf_object__open_file(argv[1], NULL);
    if (!obj || bpf_object__load(obj))
        return 1;
    int map = bpf_object__find_map_fd_by_name(obj, "budgets");
    unsigned keys[64], count = 0;
    for (int i = 4; i < argc; i += 3) {
        unsigned proto = !strcmp(argv[i], "tcp") ? IPPROTO_TCP :
                         !strcmp(argv[i], "udp") ? IPPROTO_UDP : 0;
        if (!proto) {
            fprintf(stderr, "Expected tcp or udp\n");
            return 2;
        }
        unsigned key = (proto << 16) | number(argv[i+1], 65535);
        struct budget value = {
            .limit = number(argv[i+2], UINT32_MAX),
            .enforce = !strcmp(argv[3], "enforce"),
        };
        if (bpf_map_update_elem(map, &key, &value, BPF_NOEXIST)) {
            perror("port budget");
            return 1;
        }
        keys[count++] = key;
    }
    signal(SIGINT, stop);
    signal(SIGTERM, stop);
    struct bpf_program *prog = bpf_object__find_program_by_name(obj, "portweir");
    if (!prog)
        return 1;
    struct bpf_link *link = bpf_program__attach_xdp(prog, index);
    if (!link)
        return 1;
    printf("%s %s attached\n", argv[2], argv[3]);
    fflush(stdout);
    while (!stopped) {
        sleep(5);
        for (unsigned i = 0; i < count; i++) {
            struct budget b;
            if (bpf_map_lookup_elem_flags(map, &keys[i], &b, BPF_F_LOCK)) {
                perror("read counters");
                bpf_link__destroy(link);
                return 1;
            }
            printf("%s/%u excess=%llu\n", argv[4 + 3*i], keys[i] & 65535, b.excess);
        }
        fflush(stdout);
    }
    bpf_link__destroy(link);
    bpf_object__close(obj);
    return 0;
}
