# Upstream source

- Project: [h2o/picohttpparser](https://github.com/h2o/picohttpparser)
- Release tag: [`v1.5`](https://github.com/h2o/picohttpparser/releases/tag/v1.5)
- Annotated tag object: `6fa9d6c222218f6b7f03d1572fbf2a733e3415aa`
- Tagged commit: `54413dc68acd3aca70317d3c0a8c1d45819c9de2`
- Retrieved: 2026-12-16 from `https://github.com/h2o/picohttpparser/archive/refs/tags/v1.5.tar.gz`
- License: MIT or Perl; the MIT text from `picohttpparser.c` and `test.c` is retained at crate-root `LICENSE`.

The `upstream/` directory is the unmodified tagged archive with its top-level
directory removed. `picohttpparser.c`, `picohttpparser.h`, and `test.c` total
1,356 lines. The C sources are used only for the differential oracle and fair
benchmarks; they are not linked into the Rust library.

Upstream has no standalone `LICENSE` file at this tag, so the root `LICENSE`
contains the MIT text verbatim from the source headers. The `picotest` submodule
used by upstream's own test runner is not needed by the Rust tests or C oracle.
