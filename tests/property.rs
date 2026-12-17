#![forbid(unsafe_code)]

mod common;
use common::{compare, hex};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, limit: usize) -> usize {
        (self.next() % limit as u64) as usize
    }
}

fn request(rng: &mut Rng) -> Vec<u8> {
    let method = ["GET", "POST", "HEAD", "X"][rng.below(4)];
    let paths: [&[u8]; 4] = [b"/", b"/index.html", b"/a-b_c~1", b"/\xa0"];
    let path = paths[rng.below(4)];
    let version = rng.below(2);
    let mut output = format!("{method} ").into_bytes();
    output.extend_from_slice(path);
    output.extend_from_slice(format!(" HTTP/1.{version}\r\n").as_bytes());
    for index in 0..rng.below(5) {
        let name = ["Host", "X-A", "Cookie", "|~"][rng.below(4)];
        let values: [&[u8]; 4] = [b"example.com", b"", b"a b", b"c\xa2y"];
        let value = values[rng.below(4)];
        output.extend_from_slice(name.as_bytes());
        output.extend_from_slice(b": ");
        output.extend_from_slice(value);
        output.extend_from_slice(b"\r\n");
        if index == 1 && rng.below(2) == 0 {
            output.extend_from_slice(b"  \tcontinued\r\n");
        }
    }
    output.extend_from_slice(b"\r\n");
    output
}

fn response(rng: &mut Rng) -> Vec<u8> {
    let version = rng.below(2);
    let status = 100 + rng.below(500);
    let message = ["OK", "Internal Server Error", "", "X"][rng.below(4)];
    let mut output = format!("HTTP/1.{version} {status} {message}\r\n").into_bytes();
    for _ in 0..rng.below(4) {
        let name = ["Host", "X-A", "Cookie"][rng.below(3)];
        let value = ["example.com", "", "a b"][rng.below(3)];
        output.extend_from_slice(format!("{name}: {value}\r\n").as_bytes());
    }
    output.extend_from_slice(b"\r\n");
    output
}

fn mutate(rng: &mut Rng, input: &[u8]) -> Vec<u8> {
    let mut output = input.to_vec();
    if output.is_empty() {
        return vec![b'x'];
    }
    let index = rng.below(output.len());
    match rng.below(4) {
        0 => {
            output.remove(index);
        }
        1 => output.insert(index, rng.next() as u8),
        2 => output[index] = rng.next() as u8,
        _ => output.truncate(index),
    }
    output
}

fn chunk_stream(rng: &mut Rng) -> Vec<u8> {
    let mut output = Vec::new();
    for index in 0..1 + rng.below(8) {
        let body: Vec<u8> = (0..rng.below(24))
            .map(|_| b'a' + (index % 26) as u8)
            .collect();
        output.extend_from_slice(format!("{:x}", body.len()).as_bytes());
        if rng.below(2) == 0 {
            output.extend_from_slice(b";comment=1");
        }
        output.extend_from_slice(b"\r\n");
        output.extend_from_slice(&body);
        output.extend_from_slice(b"\r\n");
    }
    output.extend_from_slice(b"0\r\n");
    if rng.below(2) == 0 {
        output.extend_from_slice(b"a: b\r\nc: d\r\n\r\n");
    }
    if rng.below(2) == 0 {
        output.extend_from_slice(b"GET /next HTTP/1.1\r\n\r\n");
    }
    output
}

#[test]
fn property_generated_requests_and_responses() {
    let mut rng = Rng(0xc150_54413dca);
    let mut inputs = Vec::new();
    for _ in 0..300 {
        let input = request(&mut rng);
        inputs.push(format!("request 0 128 {}", hex(&input)));
        let input = response(&mut rng);
        inputs.push(format!("response 0 128 {}", hex(&input)));
    }
    compare(&inputs);
}

#[test]
fn fuzz_http_mutations_match_c() {
    let mut rng = Rng(0x5eed_54413dca);
    let inputs: Vec<String> = (0..600)
        .map(|_| {
            let input = if rng.below(2) == 0 {
                request(&mut rng)
            } else {
                response(&mut rng)
            };
            let input = mutate(&mut rng, &input);
            if rng.below(2) == 0 {
                format!("request 0 128 {}", hex(&input))
            } else {
                format!("response 0 128 {}", hex(&input))
            }
        })
        .collect();
    compare(&inputs);
}

#[test]
fn property_chunk_streams_whole_and_per_byte() {
    let mut rng = Rng(0xdec0_54413dca);
    let inputs: Vec<String> = (0..500)
        .flat_map(|_| {
            let input = chunk_stream(&mut rng);
            [
                format!("chunk 1 {}", hex(&input)),
                format!("chunkbytes 1 {}", hex(&input)),
            ]
        })
        .collect();
    compare(&inputs);
}

#[test]
fn fuzz_arbitrary_chunk_bytes() {
    let mut rng = Rng(0xbadc_54413dca);
    let inputs: Vec<String> = (0..400)
        .flat_map(|_| {
            let input: Vec<u8> = (0..rng.below(96)).map(|_| rng.next() as u8).collect();
            [
                format!("chunk 0 {}", hex(&input)),
                format!("chunkbytes 0 {}", hex(&input)),
            ]
        })
        .collect();
    compare(&inputs);
}
