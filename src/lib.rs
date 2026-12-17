//! Safe, dependency-free Rust port of picohttpparser v1.5.
//!
//! HTTP values are borrowed byte slices, and every parser exposes the same
//! partial state and `-1`/`-2` status codes as the C implementation. HTTP
//! parsers take a caller-controlled `max_headers` limit matching C's header
//! array capacity, including one slot per folded continuation line.

#![forbid(unsafe_code)]

mod chunked;
mod http;

pub use chunked::{ChunkState, ChunkedDecoder, ChunkedOutcome};
pub use http::{
    Header, HeaderParse, ParseStatus, Request, Response, parse_headers, parse_request,
    parse_response,
};

/// Upstream release implemented by this crate.
pub const PICOHTTPPARSER_VERSION: &str = "1.5";
