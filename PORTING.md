# Porting picohttpparser to safe Rust

## Selection and rationale (chosen before implementation)

**Pick: [h2o/picohttpparser](https://github.com/h2o/picohttpparser), tag `v1.5`.**

PicoHTTPParser was selected because it satisfies the requirements and adds a widely deployed HTTP/1 parser to the portfolio:

- **Popular and permissively licensed:** thousands of users, deployed in H2O and Perl HTTP stacks, and dual-licensed under the Perl License or MIT. The MIT text is retained at crate root.
- **Small C library:** one parser implementation and header, well below 3,000 lines including request/response/header/chunked tests.
- **Real upstream tests:** `test.c` covers complete and incremental request/response/header parsing, malformed input, high-bit bytes, chunked decoding, trailers, and overhead limits.
- **Pinned public tag:** `v1.5` supplies a fixed reference for full-state differential tests and fair benchmarks.
- **No maintained direct safe-Rust port:** no maintained direct safe Rust port of upstream picohttpparser was found on 2026-12-16. `httparse` is a separate API/implementation, not a maintained port of this library. The exact `picohttpparser` crate name was not present on crates.io during selection.
- **Good safe-Rust fit:** zero-copy spans map to borrowed slices, while the chunk decoder's in-place compaction and explicit incremental state can be tested byte-for-byte without unsafe pointer operations.

`sheredom/utf8.h` was also surveyed but rejected because it is Unlicense rather than MIT/BSD/zlib.

## Upstream provenance and scope

The implementation uses the complete unmodified `v1.5` archive, annotated tag object `6fa9d6c222218f6b7f03d1572fbf2a733e3415aa`, commit `54413dc68acd3aca70317d3c0a8c1d45819c9de2`. See `UPSTREAM.md`. The core and upstream test source total 1,356 lines. Upstream has no standalone `LICENSE` file at this tag, so its MIT text is retained verbatim at crate-root `LICENSE`.

The port covers request/response/header parsing, complete and incremental chunk decoding, folded headers, high-bit bytes, invalid and partial inputs, encoded leftovers, and the chunk-overhead limit. A raw pointer C ABI is not exported.

## Approach

| C mechanism | Safe Rust representation |
| --- | --- |
| Pointer/length method, path, message, and header spans | Borrowed `&[u8]` slices with `Option` for C NULL |
| `phr_header.name == NULL` for folded lines | `Header.name == None` |
| Caller-provided header array capacity | Explicit `max_headers` argument on request, response, and standalone-header parsing |
| Integer return values | `ParseStatus::{Complete(usize), Incomplete, Invalid}` with C-compatible `code()` |
| Partial output fields | `Request`/`Response` structs preserving method/path/message/version/status and headers on every return path |
| In-place chunk compaction | `Vec<u8>::copy_within` followed by truncation, with decoded and encoded-leftover ranges |
| `phr_chunked_decoder` | `ChunkedDecoder` with explicit state, chunk bytes remaining, hex count, total input, and total overhead |

Request/response/header parsing preserves first-line handling, token characters, whitespace, line endings, status ranges, reason trimming, folded names, and partial values. `parse_request`, `parse_response`, and `parse_headers` take `(input, last_len, max_headers)`. The limit has C's header-array-capacity semantics: each folded continuation line consumes a slot, exactly `max_headers` lines are accepted, and encountering another header line returns `Invalid` (`-1`) with the headers parsed so far. The blank terminating line is checked before capacity, so `max_headers == 0` accepts a header-free message but rejects any header line. This retains the C caller's header-count denial-of-service guard even though Rust owns the `Vec` storage. Sequential status-digit assignment matches C on invalid later digits. The optional `last_len` fast completeness check returns incomplete before parsing an incomplete buffer.

The chunk decoder implements the same state machine and compaction order. Complete calls return decoded bytes followed by any unconsumed encoded request. Incomplete or invalid calls retain only decoded output, while counters and state remain inspectable.

## Test coverage

Run everything with `cargo test -j 2` or `make test`. There are **18 Rust tests**, all passing on the reference machine.

### Upstream coverage

`tests/upstream.rs` covers all six upstream groups: request, response, headers, chunk decoding, consume-trailer behavior, and overhead limits. It includes complete and partial request/response inputs, multiline/folded headers, invalid bytes, high-bit text, special token characters, leftover data, whole and per-byte chunk feeds, and early overhead rejection.

Additional regressions pin partial reason text on invalid status lines, partial status digits, and exact consumed lengths.

### Full-state C differential tests

`tests/c_oracle.c` builds the tagged C parser. Snapshots compare:

- Method, path, minor version, reason text, status code, consumed/error status, and every header name/value.
- Decoded bytes, encoded leftovers, chunk state, bytes remaining, hex count, total input, and total overhead.

`tests/differential.rs` covers valid, incomplete, and malformed requests/responses/headers, special characters, folded values, slowloris checks, whole and per-byte chunk streams, trailer modes, invalid encodings, and leftover requests. The C oracle accepts a header limit on every HTTP input. Boundary cases compare all three parsers with exactly the limit, one line over the limit, a zero limit, and folded continuation lines at and beyond the limit. Header-free zero-limit inputs are also checked. Oracle snapshots print C `NULL` as `NULL` and a present but empty value as `-`, so folded names and empty values cannot be conflated.

### Generated and fuzz-style tests

`tests/property.rs` adds deterministic generated comparisons:

- 600 generated request/response messages.
- 600 character-mutated HTTP messages.
- 500 random chunk streams tested both whole and per-byte (1,000 comparisons).
- 400 arbitrary chunk inputs tested both ways (800 comparisons).

The mutation suite found a real partial-state mismatch: C stores status digits sequentially, so an invalid later digit leaves a partial status. That behavior is now implemented and pinned by direct and differential tests.

## Behavior distinctions

No remaining output or state mismatch is known for defined C behavior on the supported parser/decoder surface. Intentional API distinctions are:

- Pointer/length outputs become borrowed slices and explicit `Option` values. No raw C ABI is exported because it would require unsafe pointer operations.
- Rust `Vec` owns header arrays and chunk buffers, so allocation/drop is part of those workflows. C uses caller-provided header arrays and buffers; Rust preserves the header-count bound through `max_headers` rather than through array capacity.
- C's optional SSE4.2 fast path is not reproduced. The differential oracle and Rust implementation use scalar logic with identical output semantics.
- Allocation failure follows Rust's standard allocation policy rather than C's unchecked/null behavior.

## Unsafe-free proof

The library and every Rust test/example target contain `#![forbid(unsafe_code)]`. There are no normal or development Rust dependencies and no build script. The following audit produces no unsafe blocks:

```sh
grep -RIn --include='*.rs' -E '\bunsafe[[:space:]]*\{' src tests examples
cargo tree --edges normal       # only picohttpparser-rs itself
cargo clippy -j 2 --all-targets -- -D warnings
```

`grep` was used instead of adding cargo-geiger and its dependency/toolchain overhead. The C oracle and benchmark are test-only reference programs and are not linked into the Rust library.

## Benchmarks

Command: `make benchmark ITERATIONS=10000 SAMPLES=9` (the defaults are the same). `CARGO_TARGET_DIR` is honoured both by Cargo and when locating the Rust benchmark executable. C uses `cc -O2 -std=c99`; Rust uses `--release` with thin LTO. Both implementations parse the exact same request, response, and chunk documents. Request/response measurements include header-array ownership in Rust and caller-array initialization in C. Chunk measurements include an identical fresh input allocation/copy on every iteration.

Reference environment: Linux x86_64 under gVisor, 2 available CPUs, GCC 16.2.1, rustc 1.100.1, 2026-12-17. Each table reports **best-of and arithmetic mean over nine samples of 10,000 iterations**, not a cross-platform guarantee. Checksums match exactly.

| Workflow | C best-of | C mean | Rust best-of | Rust mean | Mean C/Rust time |
| --- | ---: | ---: | ---: | ---: | ---: |
| Request parse | 0.348 µs | 0.352 µs | 0.780 µs | 0.791 µs | 2.25× faster in C |
| Response parse | 0.296 µs | 0.326 µs | 0.663 µs | 0.686 µs | 2.10× faster in C |
| Whole-buffer chunk decode | 0.037 µs | 0.038 µs | 0.046 µs | 0.046 µs | 1.21× faster in C |

C wins all three workflows. The safe borrowed API and explicit state are retained without claiming a performance win. Raw output is written to ignored `benches/results.txt`, and `benches/summarize.py` recomputes best-of and mean from that output.
