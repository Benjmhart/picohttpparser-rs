#![forbid(unsafe_code)]

use picohttpparser_rs::{ChunkedDecoder, Header, parse_headers, parse_request, parse_response};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::OnceLock;

pub fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return "-".into();
    }
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        output.push(DIGITS[(byte >> 4) as usize] as char);
        output.push(DIGITS[(byte & 15) as usize] as char);
    }
    output
}
fn unhex(text: &str) -> Vec<u8> {
    if text == "-" {
        return Vec::new();
    }
    text.as_bytes()
        .chunks_exact(2)
        .map(|pair| {
            let digit = |byte: u8| match byte {
                b'0'..=b'9' => byte - b'0',
                b'a'..=b'f' => byte - b'a' + 10,
                b'A'..=b'F' => byte - b'A' + 10,
                _ => panic!("invalid hex"),
            };
            (digit(pair[0]) << 4) | digit(pair[1])
        })
        .collect()
}

fn oracle() -> &'static PathBuf {
    static PATH: OnceLock<PathBuf> = OnceLock::new();
    PATH.get_or_init(|| {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        assert!(
            Command::new("make")
                .args(["-j", "2", "target/c-oracle"])
                .current_dir(&root)
                .status()
                .unwrap()
                .success()
        );
        root.join("target/c-oracle")
    })
}
pub fn run_c(inputs: &[String]) -> Vec<String> {
    let mut payload = inputs.join("\n");
    payload.push('\n');
    let mut child = Command::new(oracle())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let writer = std::thread::spawn(move || stdin.write_all(payload.as_bytes()));
    let output = child.wait_with_output().unwrap();
    writer.join().unwrap().unwrap();
    assert!(output.status.success(), "oracle failed: {output:?}");
    let stdout = String::from_utf8(output.stdout).unwrap();
    let lines: Vec<String> = stdout.lines().map(str::to_owned).collect();
    assert_eq!(lines.len(), inputs.len());
    lines
}
fn optional_hex(bytes: Option<&[u8]>) -> String {
    match bytes {
        Some(bytes) => hex(bytes),
        None => "NULL".into(),
    }
}
fn headers(headers: &[Header]) -> String {
    let mut output = headers.len().to_string();
    for header in headers {
        output.push(';');
        output.push_str(&optional_hex(header.name));
        output.push(':');
        output.push_str(&hex(header.value));
    }
    output
}
fn http_input(line: &str) -> (usize, usize, Vec<u8>) {
    let mut fields = line.splitn(3, ' ');
    let last_len = fields.next().unwrap().parse().unwrap();
    let max_headers = fields.next().unwrap().parse().unwrap();
    let input = unhex(fields.next().unwrap());
    (last_len, max_headers, input)
}
fn request(line: &str) -> String {
    let (last_len, max_headers, input) = http_input(line);
    let result = parse_request(&input, last_len, max_headers);
    format!(
        "R {} {} {} {} {}",
        result.status.code(),
        optional_hex(result.method),
        optional_hex(result.path),
        result.minor_version,
        headers(&result.headers)
    )
}
fn response(line: &str) -> String {
    let (last_len, max_headers, input) = http_input(line);
    let result = parse_response(&input, last_len, max_headers);
    format!(
        "S {} {} {} {} {}",
        result.status.code(),
        result.minor_version,
        result.status_code,
        optional_hex(result.message),
        headers(&result.headers)
    )
}
fn headers_only(line: &str) -> String {
    let (last_len, max_headers, input) = http_input(line);
    let result = parse_headers(&input, last_len, max_headers);
    format!("H {} {}", result.status.code(), headers(&result.headers))
}
fn chunk(line: &str, per_byte: bool) -> String {
    let (consume, input) = line.split_once(' ').unwrap();
    let input = unhex(input);
    let mut decoder = ChunkedDecoder::new(consume == "1");
    let mut decoded = Vec::new();
    let mut remaining = Vec::new();
    let mut code;
    if per_byte {
        code = -2;
        for (index, byte) in input.iter().enumerate() {
            let mut buffer = vec![*byte];
            let outcome = decoder.decode(&mut buffer);
            decoded.extend_from_slice(&buffer[..outcome.decoded]);
            code = outcome.code;
            if index + 1 == input.len() {
                remaining = buffer[outcome.decoded..].to_vec();
            }
        }
    } else {
        let mut buffer = input.to_vec();
        let outcome = decoder.decode(&mut buffer);
        decoded = buffer[..outcome.decoded].to_vec();
        remaining = buffer[outcome.decoded..].to_vec();
        code = outcome.code;
    }
    format!(
        "C {} {} {} {} {} {} {} {}",
        code,
        hex(&decoded),
        hex(&remaining),
        decoder.state() as u8,
        decoder.bytes_left_in_chunk,
        decoder.hex_count(),
        decoder.total_read(),
        decoder.total_overhead()
    )
}
pub fn run_rust(input: &str) -> String {
    let (operation, rest) = input.split_once(' ').unwrap();
    match operation {
        "request" => request(rest),
        "response" => response(rest),
        "headers" => headers_only(rest),
        "chunk" => chunk(rest, false),
        "chunkbytes" => chunk(rest, true),
        _ => panic!("bad operation"),
    }
}
pub fn compare(inputs: &[String]) {
    let expected = run_c(inputs);
    let mut failures = Vec::new();
    for (input, expected) in inputs.iter().zip(expected) {
        let actual = run_rust(input);
        if actual != expected {
            failures.push(format!("input={input}\nC={expected}\nRust={actual}"));
            if failures.len() == 5 {
                break;
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n---\n"));
}
