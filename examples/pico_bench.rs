#![forbid(unsafe_code)]
use picohttpparser_rs::{ChunkedDecoder, Header, parse_request, parse_response};
use std::hint::black_box;
use std::time::Instant;

fn header_checksum(headers: &[Header]) -> usize {
    headers
        .iter()
        .map(|header| header.name.map_or(0, |name| name.len()) + header.value.len())
        .sum()
}
fn request_bench(input: &[u8], iterations: usize, samples: usize) {
    for _ in 0..samples {
        let start = Instant::now();
        let mut checksum = 0u64;
        for _ in 0..iterations {
            let result = parse_request(input, 0, 64);
            checksum += result.status.code() as u64
                + result.method.unwrap_or(&[]).len() as u64
                + result.path.unwrap_or(&[]).len() as u64
                + result.minor_version as u64
                + result.headers.len() as u64
                + header_checksum(&result.headers) as u64;
            black_box(&result);
        }
        println!(
            "rust,request,{:.9},{iterations},{checksum}",
            start.elapsed().as_secs_f64()
        );
    }
}
fn response_bench(input: &[u8], iterations: usize, samples: usize) {
    for _ in 0..samples {
        let start = Instant::now();
        let mut checksum = 0u64;
        for _ in 0..iterations {
            let result = parse_response(input, 0, 64);
            checksum += result.status.code() as u64
                + result.minor_version as u64
                + result.status_code as u64
                + result.message.unwrap_or(&[]).len() as u64
                + result.headers.len() as u64
                + header_checksum(&result.headers) as u64;
            black_box(&result);
        }
        println!(
            "rust,response,{:.9},{iterations},{checksum}",
            start.elapsed().as_secs_f64()
        );
    }
}
fn chunk_bench(input: &[u8], iterations: usize, samples: usize) {
    for _ in 0..samples {
        let start = Instant::now();
        let mut checksum = 0u64;
        for _ in 0..iterations {
            let mut decoder = ChunkedDecoder::new(true);
            let mut buffer = input.to_vec();
            let outcome = decoder.decode(&mut buffer);
            checksum += outcome.code as u64
                + outcome.decoded as u64
                + decoder.total_read() as u64
                + decoder.total_overhead() as u64;
            if outcome.decoded > 0 {
                checksum += buffer[0] as u64 + buffer[outcome.decoded - 1] as u64;
            }
            black_box(&buffer);
        }
        println!(
            "rust,chunked,{:.9},{iterations},{checksum}",
            start.elapsed().as_secs_f64()
        );
    }
}
fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 {
        std::process::exit(2);
    }
    let iterations: usize = args[1].parse().unwrap();
    let samples: usize = args[2].parse().unwrap();
    let request = std::fs::read("benches/request.txt").unwrap();
    let response = std::fs::read("benches/response.txt").unwrap();
    let chunk = std::fs::read("benches/chunked.txt").unwrap();
    request_bench(&request, iterations, samples);
    response_bench(&response, iterations, samples);
    chunk_bench(&chunk, iterations, samples);
}
