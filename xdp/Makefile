CLANG ?= clang
CFLAGS ?= -O2 -Wall -Wextra -Werror
LDLIBS ?= -lbpf
.PHONY: all clean
all: filter.bpf.o portweir-xdp

filter.bpf.o: filter.bpf.c budget.h
	$(CLANG) $(CFLAGS) -g -target bpf -I/usr/include/$(shell $(CC) -dumpmachine) -c $< -o $@

portweir-xdp: attach.c budget.h
	$(CC) $(CFLAGS) $(LDFLAGS) $< -o $@ $(LDLIBS)

clean:
	$(RM) filter.bpf.o portweir-xdp
