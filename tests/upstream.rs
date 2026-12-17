#![forbid(unsafe_code)]

use picohttpparser_rs::{
    ChunkState, ChunkedDecoder, ParseStatus, parse_headers, parse_request, parse_response,
};

fn status(code: isize) -> ParseStatus {
    if code >= 0 {
        ParseStatus::Complete(code as usize)
    } else if code == -1 {
        ParseStatus::Invalid
    } else {
        ParseStatus::Incomplete
    }
}

#[test]
fn request_simple_headers_multiline_and_space_handling() {
    let request = parse_request(b"GET / HTTP/1.0\r\n\r\n", 0, usize::MAX);
    assert_eq!(request.status, ParseStatus::Complete(18));
    assert_eq!(request.method, Some(&b"GET"[..]));
    assert_eq!(request.path, Some(&b"/"[..]));
    assert_eq!(request.minor_version, 0);
    assert!(request.headers.is_empty());

    let request = parse_request(
        b"GET /hoge HTTP/1.1\r\nHost: example.com\r\nCookie: \r\n\r\n",
        0,
        usize::MAX,
    );
    assert_eq!(request.headers.len(), 2);
    assert_eq!(request.headers[0].name, Some(&b"Host"[..]));
    assert_eq!(request.headers[0].value, b"example.com");
    assert_eq!(request.headers[1].name, Some(&b"Cookie"[..]));
    assert!(request.headers[1].value.is_empty());
    assert_eq!(request.minor_version, 1);

    let request = parse_request(
        b"GET / HTTP/1.0\r\nfoo: \r\nfoo: b\r\n  \tc\r\n\r\n",
        0,
        usize::MAX,
    );
    assert_eq!(request.headers.len(), 3);
    assert!(request.headers[0].value.is_empty());
    assert_eq!(request.headers[1].value, b"b");
    assert_eq!(request.headers[2].name, None);
    assert_eq!(request.headers[2].value, b"  \tc");

    let request = parse_request(b"GET / HTTP/1.0\r\nfoo: a \t \r\n\r\n", 0, usize::MAX);
    assert_eq!(request.headers[0].value, b"a");
    let request = parse_request(b"GET   /   HTTP/1.0\r\n\r\n", 0, usize::MAX);
    assert_eq!(request.path, Some(&b"/"[..]));
}

#[test]
fn request_partial_and_invalid_inputs() {
    for (input, expected) in [
        (&b"GET / HTTP/1.0\r\n\r"[..], -2),
        (&b"GET / HTTP/1.0\r\nfoo : ab\r\n\r\n"[..], -1),
        (&b"GET"[..], -2),
        (&b"GET "[..], -2),
        (&b"GET /"[..], -2),
        (&b"GET / "[..], -2),
        (&b"GET / H"[..], -2),
        (&b"GET / HTTP/1."[..], -2),
        (&b"GET / HTTP/1.0"[..], -2),
        (&b"GET / HTTP/1.0\r"[..], -2),
        (&b" / HTTP/1.0\r\n\r\n"[..], -1),
        (&b"GET  HTTP/1.0\r\n\r\n"[..], -1),
        (&b"GET / HTTP/1.0\r\n:a\r\n\r\n"[..], -1),
        (&b"GET / HTTP/1.0\r\n :a\r\n\r\n"[..], -1),
        (&b"G\0T / HTTP/1.0\r\n\r\n"[..], -1),
        (&b"G\tT / HTTP/1.0\r\n\r\n"[..], -1),
        (&b":GET / HTTP/1.0\r\n\r\n"[..], -1),
        (&b"GET /\x7fhello HTTP/1.0\r\n\r\n"[..], -1),
        (&b"GET / HTTP/1.0\r\na\0b: c\r\n\r\n"[..], -1),
        (&b"GET / HTTP/1.0\r\nab: c\0d\r\n\r\n"[..], -1),
        (&b"GET / HTTP/1.0\r\na\x1bb: c\r\n\r\n"[..], -1),
        (&b"GET / HTTP/1.0\r\nab: c\x1b\r\n\r\n"[..], -1),
        (&b"GET / HTTP/1.0\r\n/: 1\r\n\r\n"[..], -1),
        (&b"GET / HTTP/1.0\r\n\x7b: 1\r\n\r\n"[..], -1),
    ] {
        assert_eq!(
            parse_request(input, 0, usize::MAX).status,
            status(expected),
            "{input:?}"
        );
    }

    assert_eq!(parse_request(b"GET", 0, usize::MAX).method, None);
    assert_eq!(
        parse_request(b"GET ", 0, usize::MAX).method,
        Some(&b"GET"[..])
    );
    assert_eq!(parse_request(b"GET /", 0, usize::MAX).path, None);
    assert_eq!(
        parse_request(b"GET / ", 0, usize::MAX).path,
        Some(&b"/"[..])
    );
    assert_eq!(
        parse_request(b"GET / HTTP/1.0", 0, usize::MAX).minor_version,
        -1
    );
    assert_eq!(
        parse_request(b"GET / HTTP/1.0\r", 0, usize::MAX).minor_version,
        0
    );

    let input = b"GET /hoge HTTP/1.0\r\n\r";
    assert_eq!(
        parse_request(input, input.len() - 1, usize::MAX).status,
        ParseStatus::Incomplete
    );
    let input = b"GET /hoge HTTP/1.0\r\n\r\n";
    assert_eq!(
        parse_request(input, input.len() - 1, usize::MAX).status,
        ParseStatus::Complete(input.len())
    );
}

#[test]
fn request_accepts_high_bit_bytes_and_special_token_chars() {
    let request = parse_request(b"GET /\xa0 HTTP/1.0\r\nh: c\xa2y\r\n\r\n", 0, usize::MAX);
    assert!(matches!(request.status, ParseStatus::Complete(_)));
    assert_eq!(request.path, Some(&b"/\xa0"[..]));
    assert_eq!(request.headers[0].value, b"c\xa2y");
    let request = parse_request(b"GET / HTTP/1.0\r\n\x7c\x7e: 1\r\n\r\n", 0, usize::MAX);
    assert_eq!(request.headers[0].name, Some(&b"|~"[..]));
}

#[test]
fn response_simple_headers_status_and_reason() {
    let response = parse_response(b"HTTP/1.0 200 OK\r\n\r\n", 0, usize::MAX);
    assert_eq!(response.status, ParseStatus::Complete(19));
    assert_eq!(response.status_code, 200);
    assert_eq!(response.message, Some(&b"OK"[..]));
    assert_eq!(response.minor_version, 0);

    let response = parse_response(b"HTTP/1.0 500 Internal Server Error\r\n\r\n", 0, usize::MAX);
    assert_eq!(response.status_code, 500);
    assert_eq!(response.message, Some(&b"Internal Server Error"[..]));

    let response = parse_response(b"HTTP/1.1 200\r\n\r\n", 0, usize::MAX);
    assert_eq!(response.message, Some(&b""[..]));

    let response = parse_response(b"HTTP/1.1   200   OK\r\n\r\n", 0, usize::MAX);
    assert_eq!(response.message, Some(&b"OK"[..]));

    let response = parse_response(b"HTTP/1.1 200 OK\r\nbar: \t b\t \t\r\n\r\n", 0, usize::MAX);
    assert_eq!(response.headers[0].value, b"b");

    for input in [
        &b"HTTP/1.1 100 OK\r\n\r\n"[..],
        &b"HTTP/1.1 599 OK\r\n\r\n"[..],
    ] {
        assert!(matches!(
            parse_response(input, 0, usize::MAX).status,
            ParseStatus::Complete(_)
        ));
    }
    assert_eq!(
        parse_response(b"HTTP/1.1 200X\r\n\r\n", 0, usize::MAX).message,
        Some(&b"X"[..])
    );
    assert_eq!(
        parse_response(b"HTTP/1.1 56 Internal Server Error\r\n\r\n", 0, usize::MAX).status_code,
        560
    );
    assert_eq!(
        parse_response(b"HTTP/1.0 4+17 OK\r\n\r\n", 0, usize::MAX).status_code,
        400
    );
    for input in [
        &b"HTTP/1. 200 OK\r\n\r\n"[..],
        &b"HTTP/1.2z 200 OK\r\n\r\n"[..],
        &b"HTTP/1.1  OK\r\n\r\n"[..],
        &b"HTTP/1.1 099 OK\r\n\r\n"[..],
        &b"HTTP/1.1 600 OK\r\n\r\n"[..],
        &b"HTTP/1.1 200X\r\n\r\n"[..],
        &b"HTTP/1.1 200X \r\n\r\n"[..],
        &b"HTTP/1.1 200X OK\r\n\r\n"[..],
    ] {
        assert_eq!(
            parse_response(input, 0, usize::MAX).status,
            ParseStatus::Invalid
        );
    }
}

#[test]
fn response_partial_inputs_and_slowloris_check() {
    for input in [
        &b"H"[..],
        &b"HTTP/1."[..],
        &b"HTTP/1.1"[..],
        &b"HTTP/1.1 "[..],
        &b"HTTP/1.1 2"[..],
        &b"HTTP/1.1 200"[..],
        &b"HTTP/1.1 200 "[..],
        &b"HTTP/1.1 200 O"[..],
        &b"HTTP/1.1 200 OK\r"[..],
        &b"HTTP/1.1 200 OK\r\n"[..],
        &b"HTTP/1.1 200 OK\n"[..],
        &b"HTTP/1.1 200 OK\r\nA: 1\r"[..],
        &b"HTTP/1.1 200 OK\r\nA: 1\r\n"[..],
    ] {
        assert_eq!(
            parse_response(input, 0, usize::MAX).status,
            ParseStatus::Incomplete
        );
    }
    assert_eq!(parse_response(b"HTTP/1.1", 0, usize::MAX).minor_version, -1);
    assert_eq!(parse_response(b"HTTP/1.1 ", 0, usize::MAX).minor_version, 1);
    assert_eq!(
        parse_response(b"HTTP/1.1 200", 0, usize::MAX).status_code,
        0
    );
    assert_eq!(
        parse_response(b"HTTP/1.1 200 ", 0, usize::MAX).status_code,
        200
    );
    assert_eq!(
        parse_response(b"HTTP/1.1 200 OK\r", 0, usize::MAX).message,
        None
    );
    assert_eq!(
        parse_response(b"HTTP/1.1 200 OK\r\n", 0, usize::MAX).message,
        Some(&b"OK"[..])
    );
    assert_eq!(
        parse_response(b"HTTP/1.1 200 OK\r\nA: 1\r\n", 0, usize::MAX)
            .headers
            .len(),
        1
    );

    let input = b"HTTP/1.0 200 OK\r\n\r";
    assert_eq!(
        parse_response(input, input.len() - 1, usize::MAX).status,
        ParseStatus::Incomplete
    );
    let input = b"HTTP/1.0 200 OK\r\n\r\n";
    assert_eq!(
        parse_response(input, input.len() - 1, usize::MAX).status,
        ParseStatus::Complete(input.len())
    );
}

#[test]
fn standalone_headers_and_limit() {
    let parsed = parse_headers(b"Host: example.com\r\nCookie: \r\n\r\n", 0, usize::MAX);
    assert_eq!(parsed.headers.len(), 2);
    assert_eq!(parsed.headers[0].value, b"example.com");
    assert!(parsed.headers[1].value.is_empty());
    let input = b"Host: example.com\r\nCookie: \r\n\r\n";
    let parsed = parse_headers(input, 1, usize::MAX);
    assert_eq!(parsed.status, ParseStatus::Complete(input.len()));
    assert_eq!(
        parse_headers(b"Host: example.com\r\nCookie: \r\n\r", 0, usize::MAX).status,
        ParseStatus::Incomplete
    );
    assert_eq!(
        parse_headers(b"Host: e\x7fample.com\r\nCookie: \r\n\r", 0, usize::MAX).status,
        ParseStatus::Invalid
    );
}

#[test]
fn header_count_limit_applies_to_every_http_parser() {
    let request_input = b"GET / HTTP/1.1\r\nA: 1\r\nB: 2\r\n\r\n";
    let request = parse_request(request_input, 0, 2);
    assert_eq!(request.status, ParseStatus::Complete(request_input.len()));
    assert_eq!(request.headers.len(), 2);
    for max_headers in [0, 1] {
        let request = parse_request(request_input, 0, max_headers);
        assert_eq!(request.status, ParseStatus::Invalid);
        assert_eq!(request.headers.len(), max_headers);
    }

    let response_input = b"HTTP/1.1 200 OK\r\nA: 1\r\nB: 2\r\n\r\n";
    let response = parse_response(response_input, 0, 2);
    assert_eq!(response.status, ParseStatus::Complete(response_input.len()));
    assert_eq!(response.headers.len(), 2);
    for max_headers in [0, 1] {
        let response = parse_response(response_input, 0, max_headers);
        assert_eq!(response.status, ParseStatus::Invalid);
        assert_eq!(response.headers.len(), max_headers);
    }

    let headers_input = b"A: 1\r\nB: 2\r\n\r\n";
    let headers = parse_headers(headers_input, 0, 2);
    assert_eq!(headers.status, ParseStatus::Complete(headers_input.len()));
    assert_eq!(headers.headers.len(), 2);
    for max_headers in [0, 1] {
        let headers = parse_headers(headers_input, 0, max_headers);
        assert_eq!(headers.status, ParseStatus::Invalid);
        assert_eq!(headers.headers.len(), max_headers);
    }

    assert!(matches!(
        parse_request(b"GET / HTTP/1.1\r\n\r\n", 0, 0).status,
        ParseStatus::Complete(_)
    ));
    assert!(matches!(
        parse_response(b"HTTP/1.1 200 OK\r\n\r\n", 0, 0).status,
        ParseStatus::Complete(_)
    ));
    assert_eq!(
        parse_headers(b"\r\n", 0, 0).status,
        ParseStatus::Complete(2)
    );

    let folded_input = b"A: 1\r\n continued\r\n\r\n";
    let folded = parse_headers(folded_input, 0, 2);
    assert_eq!(folded.status, ParseStatus::Complete(folded_input.len()));
    assert_eq!(folded.headers[1].name, None);
    let over_limit = parse_headers(folded_input, 0, 1);
    assert_eq!(over_limit.status, ParseStatus::Invalid);
    assert_eq!(over_limit.headers.len(), 1);
}

fn decode_whole(input: &[u8], consume_trailer: bool) -> (isize, Vec<u8>, Vec<u8>, ChunkedDecoder) {
    let mut decoder = ChunkedDecoder::new(consume_trailer);
    let mut buffer = input.to_vec();
    let outcome = decoder.decode(&mut buffer);
    let decoded = buffer[..outcome.decoded].to_vec();
    let remaining = buffer[outcome.decoded..].to_vec();
    (outcome.code, decoded, remaining, decoder)
}

fn decode_per_byte(
    input: &[u8],
    consume_trailer: bool,
) -> (isize, Vec<u8>, Vec<u8>, ChunkedDecoder) {
    let mut decoder = ChunkedDecoder::new(consume_trailer);
    let mut decoded = Vec::new();
    let mut remaining = Vec::new();
    let mut code = -2;
    for (index, byte) in input.iter().enumerate() {
        let mut buffer = vec![*byte];
        let outcome = decoder.decode(&mut buffer);
        decoded.extend_from_slice(&buffer[..outcome.decoded]);
        if index + 1 != input.len() {
            assert_eq!(outcome.code, -2);
        }
        code = outcome.code;
        remaining = buffer[outcome.decoded..].to_vec();
    }
    (code, decoded, remaining, decoder)
}

#[test]
fn chunked_whole_and_per_byte_match() {
    for (input, expected) in [
        (&b"b\r\nhello world\r\n0\r\n"[..], &b"hello world"[..]),
        (
            &b"6\r\nhello \r\n5\r\nworld\r\n0\r\n"[..],
            &b"hello world"[..],
        ),
        (
            &b"6;comment=hi\r\nhello \r\n5\r\nworld\r\n0\r\n"[..],
            &b"hello world"[..],
        ),
        (
            &b"6 ; comment\r\nhello \r\n5\r\nworld\r\n0\r\n"[..],
            &b"hello world"[..],
        ),
    ] {
        let (code, decoded, remaining, _) = decode_whole(input, false);
        assert_eq!(code, 0);
        assert_eq!(decoded, expected);
        assert!(remaining.is_empty());
        let (code, decoded, remaining, _) = decode_per_byte(input, false);
        assert_eq!(code, 0);
        assert_eq!(decoded, expected);
        assert!(remaining.is_empty());
    }
}

#[test]
fn chunked_failures_and_left_data() {
    for input in [
        &b"z\r\nabcdefg"[..],
        &b"1x\r\na\r\n0\r\n"[..],
        &b"6\nhello \r\n5\r\nworld\r\n0\r\n"[..],
        &b"6\r\nhello \n5\r\nworld\r\n0\r\n"[..],
        &b"6\r\nhello \r\n5\r\nworld\n0\r\n"[..],
        &b"6\r\nhello \r\n5\r\nworld\n0\r\n"[..],
        &b"6\r\nhello \r\n5\r\nworld\r\n0\n"[..],
        &b"6\rX\nhello \n5\r\nworld\r\n0\r\n"[..],
    ] {
        let (code, _, _, _) = decode_whole(input, false);
        assert_eq!(code, -1, "{input:?}");
    }
    let (code, decoded, remaining, _) =
        decode_whole(b"5\r\nabcde\r\n0\r\n\r\nGET / HTTP/1.1\r\n\r\n", true);
    assert_eq!(code, 18);
    assert_eq!(decoded, b"abcde");
    assert_eq!(remaining, b"GET / HTTP/1.1\r\n\r\n");
    let (code, _, _, decoder) = decode_whole(b"6\r\nhello \r\nffffffffffffffff\r\nabcdefg", false);
    assert_eq!(code, -2);
    let (code, _, _, _) = decode_whole(b"6\r\nhello \r\nfffffffffffffffff\r\nabcdefg", false);
    assert_eq!(code, -1);
    assert_eq!(decoder.state(), ChunkState::ChunkData);
}

#[test]
fn chunked_consume_trailer_modes() {
    for input in [
        &b"b\r\nhello world\r\n0\r\n\r\n"[..],
        &b"6\r\nhello \r\n5\r\nworld\r\n0\r\na: b\r\nc: d\r\n\r\n"[..],
        &b"b\r\nhello world\r\n0\r\n\n"[..],
        &b"6\r\nhello \r\n5\r\nworld\r\n0\r\na: b\nc: d\n\n"[..],
    ] {
        let (code, decoded, remaining, _) = decode_whole(input, true);
        assert_eq!(code, 0);
        assert_eq!(decoded, b"hello world");
        assert!(remaining.is_empty());
        let (code, decoded, _, _) = decode_per_byte(input, true);
        assert_eq!(code, 0);
        assert_eq!(decoded, b"hello world");
    }
}

fn overhead(chunk_len: usize, chunk_count: usize, extra: &str) -> isize {
    let mut decoder = ChunkedDecoder::default();
    for _ in 0..chunk_count {
        let mut header = format!("{chunk_len:x}{extra}\r\n").into_bytes();
        let code = decoder.decode(&mut header).code;
        if code != -2 {
            return code;
        }
        let mut body = vec![b'A'; chunk_len];
        let code = decoder.decode(&mut body).code;
        if code != -2 {
            return code;
        }
        let mut ending = b"\r\n".to_vec();
        let code = decoder.decode(&mut ending).code;
        if code != -2 {
            return code;
        }
    }
    let mut ending = b"0\r\n\r\n".to_vec();
    decoder.decode(&mut ending).code
}

#[test]
fn chunked_overhead_limit_and_counters() {
    assert_eq!(overhead(100, 10000, ""), 2);
    assert_eq!(overhead(10, 100000, ""), 2);
    assert_eq!(overhead(1, 1000000, ""), -1);
    assert_eq!(overhead(10, 100000, "; tiny=1"), 2);
    assert_eq!(
        overhead(
            10,
            100000,
            "; large=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
        ),
        -1
    );
}
