CC ?= cc
CFLAGS ?= -O2 -std=c99 -Wall -Wextra
LDLIBS ?= -lm
ITERATIONS ?= 10000
SAMPLES ?= 9
CARGO_TARGET_DIR ?= target
export CARGO_TARGET_DIR

.PHONY: all test benchmark clean
all: target/c-oracle

target/c-oracle: tests/c_oracle.c upstream/picohttpparser.c upstream/picohttpparser.h
	@mkdir -p target
	$(CC) $(CPPFLAGS) $(CFLAGS) -Iupstream tests/c_oracle.c upstream/picohttpparser.c -o $@ $(LDFLAGS) $(LDLIBS)

test: all
	cargo test -j 2

benches/c_bench: benches/c_bench.c upstream/picohttpparser.c upstream/picohttpparser.h
	$(CC) $(CPPFLAGS) $(CFLAGS) -Iupstream benches/c_bench.c upstream/picohttpparser.c -o $@ $(LDFLAGS) $(LDLIBS)

benchmark: benches/c_bench
	cargo build --release -j 2 --example pico_bench
	./benches/c_bench $(ITERATIONS) $(SAMPLES) > benches/results.txt
	"$(CARGO_TARGET_DIR)/release/examples/pico_bench" $(ITERATIONS) $(SAMPLES) >> benches/results.txt
	@cat benches/results.txt
	@python3 benches/summarize.py benches/results.txt

clean:
	cargo clean
	rm -f benches/c_bench
