# picohttpparser-rs

A safe, dependency-free Rust port of [h2o/picohttpparser](https://github.com/h2o/picohttpparser) **v1.5** (`54413dc68acd3aca70317d3c0a8c1d45819c9de2`). The MIT licence text is retained at crate-root `LICENSE`.

## Why this port

PicoHTTPParser is a popular, compact HTTP/1 parser with request, response, header, and chunked-decoding tests. No maintained direct safe-Rust port was found during selection. The full rationale appears first in [PORTING.md](PORTING.md).

## Rust API

```rust
use picohttpparser_rs::{ChunkedDecoder, ParseStatus, parse_request};

let input = b"GET /index.html HTTP/1.1\r\nHost: example.com\r\n\r\n";
let request = parse_request(input, 0, 16);
assert_eq!(request.status, ParseStatus::Complete(input.len()));
assert_eq!(request.method, Some(&b"GET"[..]));
assert_eq!(request.path, Some(&b"/index.html"[..]));
assert_eq!(request.minor_version, 1);
assert_eq!(request.headers[0].value, b"example.com");

let mut decoder = ChunkedDecoder::new(true);
let mut input = b"5\r\nhello\r\n0\r\n\r\n".to_vec();
let outcome = decoder.decode(&mut input);
assert_eq!(outcome.code, 0);
assert_eq!(&input[..outcome.decoded], b"hello");
```

HTTP fields are borrowed byte slices, including folded headers with `name == None`. The third argument to request, response, and standalone-header parsing is `max_headers`, the caller-controlled header-line limit. Folded continuation lines count as headers; exceeding the limit returns `Invalid` (`-1`), while a zero limit accepts messages with no headers. Every parser exposes `Complete(consumed)`, `Incomplete` (`-2`), or `Invalid` (`-1`) status, plus partial method/path/message/version/status fields and header counts.

`ChunkedDecoder` supports whole-buffer and incremental feeds. It compacts decoded bytes in place, retains complete-call encoded leftovers, and exposes its state, remaining chunk length, hex count, total input, and overhead counters.

## Build and test

```sh
cargo test -j 2                 # upstream, differential, and generated/fuzz tests
cargo clippy -j 2 --all-targets -- -D warnings
make test                       # builds the C oracle first
make benchmark                  # best-of and mean over nine matched samples
```

The library has no dependencies, build script, C linkage, or unsafe code. Every Rust target uses `#![forbid(unsafe_code)]`. Differential tests compare complete output state with the tagged C implementation without FFI.

A pointer-based C ABI is intentionally not exported. The original implementation remains in `upstream/` for testing and fair benchmarks.

See [PORTING.md](PORTING.md) for architecture, complete validation evidence, behavior distinctions, unsafe-free proof, and measured results.
