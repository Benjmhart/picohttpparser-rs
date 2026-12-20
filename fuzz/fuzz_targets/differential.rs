//! Differential fuzz target: feed arbitrary bytes to both the safe Rust port
//! and the pinned C reference (the same hex-framed subprocess oracle used by
//! `tests/`) and assert that request and response parsing agree.

#![no_main]

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Mutex, OnceLock};

use picohttpparser_rs::{Header, parse_request, parse_response};

const MAX_HEADERS: usize = 16;

struct Oracle {
    stdin: ChildStdin,
    stdout: BufReader<std::process::ChildStdout>,
    _child: Child,
}

impl Oracle {
    fn start(root: &Path) -> Self {
        let binary = root.join("target/c-oracle");
        let mut child = Command::new(binary)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("start C oracle");
        let stdin = child.stdin.take().expect("oracle stdin");
        let stdout = BufReader::new(child.stdout.take().expect("oracle stdout"));
        Oracle {
            stdin,
            stdout,
            _child: child,
        }
    }

    fn query(&mut self, command: &str) -> String {
        writeln!(self.stdin, "{command}").expect("write to C oracle");
        self.stdin.flush().expect("flush C oracle");
        let mut line = String::new();
        let read = self.stdout.read_line(&mut line).expect("read from C oracle");
        assert_ne!(read, 0, "C oracle exited unexpectedly for {command}");
        line.trim_end_matches(['\n', '\r']).to_owned()
    }
}

fn hex(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return "-".to_owned();
    }
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        output.push(DIGITS[(byte >> 4) as usize] as char);
        output.push(DIGITS[(byte & 15) as usize] as char);
    }
    output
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

fn rust_request(input: &[u8]) -> String {
    let result = parse_request(input, 0, MAX_HEADERS);
    format!(
        "R {} {} {} {} {}",
        result.status.code(),
        optional_hex(result.method),
        optional_hex(result.path),
        result.minor_version,
        headers(&result.headers)
    )
}

fn rust_response(input: &[u8]) -> String {
    let result = parse_response(input, 0, MAX_HEADERS);
    format!(
        "S {} {} {} {} {}",
        result.status.code(),
        result.minor_version,
        result.status_code,
        optional_hex(result.message),
        headers(&result.headers)
    )
}

fn oracle() -> &'static Mutex<Oracle> {
    static ORACLE: OnceLock<Mutex<Oracle>> = OnceLock::new();
    ORACLE.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("fuzz crate has a parent");
        let status = Command::new("make")
            .args(["-C"])
            .arg(root)
            .args(["-j", "2", "target/c-oracle"])
            .status()
            .expect("run make for the C oracle");
        assert!(status.success(), "failed to build the C oracle");
        Mutex::new(Oracle::start(root))
    })
}

libfuzzer_sys::fuzz_target!(|data: &[u8]| {
    let input = data;
    let mut oracle = oracle().lock().expect("oracle lock");
    let encoded = hex(input);

    let expected = oracle.query(&format!("request 0 {MAX_HEADERS} {encoded}"));
    let actual = rust_request(input);
    assert_eq!(actual, expected, "request input={input:?}");

    let expected = oracle.query(&format!("response 0 {MAX_HEADERS} {encoded}"));
    let actual = rust_response(input);
    assert_eq!(actual, expected, "response input={input:?}");
});
