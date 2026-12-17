#![forbid(unsafe_code)]

mod common;
use common::compare;

#[test]
fn differential_requests_responses_and_headers() {
    let inputs = vec![
        "request 0 128 474554202f20485454502f312e300d0a0d0a".into(),
        "request 0 128 474554202f20485454502f312e300d0a0d".into(),
        "request 0 128 474554202f686f676520485454502f312e310d0a486f73743a206578616d706c652e636f6d0d0a436f6f6b69653a200d0a0d0a".into(),
        "request 0 128 474554202f20485454502f312e300d0a666f6f3a200d0a666f6f3a20620d0a202009630d0a0d0a".into(),
        "request 0 128 474554202f20485454502f312e300d0a666f6f203a2061620d0a0d0a".into(),
        "request 0 128 474554".into(),
        "request 0 128 47455420".into(),
        "request 0 128 474554202f".into(),
        "request 0 128 474554202f20".into(),
        "request 0 128 474554202f20485454502f312e300d0a".into(),
        format!("request {} 128 {}", b"GET /hoge HTTP/1.0\r\n\r".len() - 1, common::hex(b"GET /hoge HTTP/1.0\r\n\r")),
        format!("request {} 128 {}", b"GET /hoge HTTP/1.0\r\n\r\n".len() - 1, common::hex(b"GET /hoge HTTP/1.0\r\n\r\n")),
        "request 0 128 474554202f20485454502f312e300d0a3a610d0a0d0a".into(),
        "request 0 128 474554202f20485454502f312e300d0a203a610d0a0d0a".into(),
        "request 0 128 470054202f20485454502f312e300d0a0d0a".into(),
        "request 0 128 470954202f20485454502f312e300d0a0d0a".into(),
        format!("request 0 128 {}", common::hex(b"GET /\xa0 HTTP/1.0\r\nh: c\xa2y\r\n\r\n")),
        "request 0 128 474554202f20485454502f312e300d0a7c7e3a20310d0a0d0a".into(),
        "request 0 128 474554202f20485454502f312e300d0a7b3a20310d0a0d0a".into(),
        "response 0 128 485454502f312e3020323030204f4b0d0a0d0a".into(),
        "response 0 128 485454502f312e302035303020496e7465726e616c20536572766572204572726f720d0a0d0a".into(),
        "response 0 128 485454502f312e3120323030204f4b0d0a0d".into(),
        "response 0 128 485454502f312e31203230300d0a0d0a".into(),
        "response 0 128 485454502f312e3120323030580d0a0d0a".into(),
        "response 0 128 485454502f312e3120303939204f4b0d0a0d0a".into(),
        "response 0 128 485454502f312e3120363030204f4b0d0a0d0a".into(),
        "response 0 128 485454502f312e3120323030204f4b0d0a413a20310d0a".into(),
        format!("response {} 128 {}", b"HTTP/1.0 200 OK\r\n\r".len() - 1, common::hex(b"HTTP/1.0 200 OK\r\n\r")),
        format!("response {} 128 {}", b"HTTP/1.0 200 OK\r\n\r\n".len() - 1, common::hex(b"HTTP/1.0 200 OK\r\n\r\n")),
        "headers 0 128 486f73743a206578616d706c652e636f6d0d0a436f6f6b69653a200d0a0d0a".into(),
        "headers 1 128 486f73743a206578616d706c652e636f6d0d0a436f6f6b69653a200d0a0d0a".into(),
        "headers 0 128 486f73743a20657f616d706c652e636f6d0d0a436f6f6b69653a200d0a0d".into(),
    ];
    compare(&inputs);
}

#[test]
fn differential_header_limits() {
    type Document<'a> = (&'a str, &'a [u8], &'a [u8], &'a [u8]);
    let documents: [Document<'_>; 3] = [
        (
            "request",
            b"GET / HTTP/1.1\r\nA: 1\r\nB:\r\n\r\n",
            b"GET / HTTP/1.1\r\nA: 1\r\n \tcontinued\r\n\r\n",
            b"GET / HTTP/1.1\r\n\r\n",
        ),
        (
            "response",
            b"HTTP/1.1 200 OK\r\nA: 1\r\nB:\r\n\r\n",
            b"HTTP/1.1 200 OK\r\nA: 1\r\n \tcontinued\r\n\r\n",
            b"HTTP/1.1 200 OK\r\n\r\n",
        ),
        (
            "headers",
            b"A: 1\r\nB:\r\n\r\n",
            b"A: 1\r\n \tcontinued\r\n\r\n",
            b"\r\n",
        ),
    ];
    let mut inputs = Vec::new();
    for (operation, two_headers, folded, no_headers) in documents {
        for (max_headers, input) in [
            (2, two_headers), // Exactly at the limit.
            (1, two_headers), // One more header line than the limit.
            (0, two_headers),
            (2, folded), // A continuation line in the final available slot.
            (1, folded), // A continuation line beyond the limit is also an error.
            (0, no_headers),
        ] {
            inputs.push(format!(
                "{operation} 0 {max_headers} {}",
                common::hex(input)
            ));
        }
    }
    compare(&inputs);
}

#[test]
fn differential_chunked_whole_per_byte_and_leftovers() {
    let inputs = vec![
        "chunk 0 620d0a68656c6c6f20776f726c640d0a300d0a".into(),
        "chunkbytes 0 620d0a68656c6c6f20776f726c640d0a300d0a".into(),
        "chunk 0 363b636f6d6d656e743d68690d0a68656c6c6f200d0a350d0a776f726c640d0a300d0a".into(),
        "chunkbytes 0 363b636f6d6d656e743d68690d0a68656c6c6f200d0a350d0a776f726c640d0a300d0a"
            .into(),
        "chunk 1 620d0a68656c6c6f20776f726c640d0a300d0a0d0a".into(),
        "chunkbytes 1 620d0a68656c6c6f20776f726c640d0a300d0a0d0a".into(),
        "chunk 1 620d0a68656c6c6f20776f726c640d0a300d0a0a".into(),
        "chunkbytes 1 620d0a68656c6c6f20776f726c640d0a300d0a0a".into(),
        "chunk 1 350d0a61626364650d0a300d0a0d0a474554202f20485454502f312e310d0a0d0a".into(),
        "chunk 0 7a0d0a61626364656667".into(),
        "chunkbytes 0 7a0d0a61626364656667".into(),
        "chunk 0 360a68656c6c6f200d0a350d0a776f726c640d0a300d0a".into(),
        "chunkbytes 0 360a68656c6c6f200d0a350d0a776f726c640d0a300d0a".into(),
        "chunk 0 360d0a68656c6c6f200d0a66666666666666666666666666666666660d0a61626364656667".into(),
        "chunk 0 360d0a68656c6c6f200d0a6666666666666666666666666666666666660d0a61626364656667"
            .into(),
    ];
    compare(&inputs);
}
