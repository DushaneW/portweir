// SPDX-License-Identifier: GPL-2.0-only
#include "budget.h"
#include <linux/if_ether.h>
#include <linux/ip.h>
#include <linux/ipv6.h>
#include <linux/in.h>
#include <linux/tcp.h>
#include <linux/udp.h>
#include <bpf/bpf_helpers.h>
#include <bpf/bpf_endian.h>

struct {
    __uint(type, BPF_MAP_TYPE_HASH);
    __uint(max_entries, 64);
    __type(key, __u32);
    __type(value, struct budget);
} budgets SEC(".maps");

static __always_inline int charge(__u32 key)
{
    struct budget *b = bpf_map_lookup_elem(&budgets, &key);
    if (!b)
        return XDP_PASS;

    __u64 second = bpf_ktime_get_ns() / 1000000000;
    int action = XDP_PASS;
    bpf_spin_lock(&b->lock);
    if (second > b->second) {
        b->second = second;
        b->used = 0;
    }
    if (++b->used > b->limit) {
        b->excess++;
        if (b->enforce)
            action = XDP_DROP;
    }
    bpf_spin_unlock(&b->lock);
    return action;
}

SEC("xdp")
int portweir(struct xdp_md *ctx)
{
    void *end = (void *)(long)ctx->data_end;
    struct ethhdr *eth = (void *)(long)ctx->data;
    if ((void *)(eth + 1) > end)
        return XDP_PASS;

    void *payload;
    __u8 proto;
    if (eth->h_proto == bpf_htons(ETH_P_IP)) {
        struct iphdr *ip = (void *)(eth + 1);
        if ((void *)(ip + 1) > end || ip->ihl < 5 ||
            (ip->frag_off & bpf_htons(0x3fff)))
            return XDP_PASS;
        proto = ip->protocol;
        payload = (void *)ip + ip->ihl * 4;
    } else if (eth->h_proto == bpf_htons(ETH_P_IPV6)) {
        struct ipv6hdr *ip = (void *)(eth + 1);
        if ((void *)(ip + 1) > end)
            return XDP_PASS;
        proto = ip->nexthdr;
        payload = ip + 1;
    } else {
        return XDP_PASS;
    }

    if (proto == IPPROTO_UDP) {
        struct udphdr *udp = payload;
        if ((void *)(udp + 1) <= end)
            return charge((IPPROTO_UDP << 16) | bpf_ntohs(udp->dest));
    } else if (proto == IPPROTO_TCP) {
        struct tcphdr *tcp = payload;
        if ((void *)(tcp + 1) <= end && tcp->syn && !tcp->ack)
            return charge((IPPROTO_TCP << 16) | bpf_ntohs(tcp->dest));
    }
    return XDP_PASS;
}

char LICENSE[] SEC("license") = "GPL";
