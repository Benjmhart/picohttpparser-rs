#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChunkState {
    ChunkSize,
    ChunkExtension,
    ChunkHeaderExpectLf,
    ChunkData,
    ChunkDataExpectCr,
    ChunkDataExpectLf,
    TrailersLineHead,
    TrailersLineMiddle,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChunkedOutcome {
    /// C return value: remaining encoded bytes on completion, -1 invalid, -2 incomplete.
    pub code: isize,
    /// Number of decoded bytes now at the start of the input vector.
    pub decoded: usize,
    /// Encoded bytes remaining after `decoded` when `code >= 0`.
    pub remaining: usize,
}

#[derive(Clone, Debug)]
pub struct ChunkedDecoder {
    pub consume_trailer: bool,
    pub bytes_left_in_chunk: usize,
    state: ChunkState,
    hex_count: usize,
    total_read: usize,
    total_overhead: usize,
}

impl Default for ChunkedDecoder {
    fn default() -> Self {
        Self {
            consume_trailer: false,
            bytes_left_in_chunk: 0,
            state: ChunkState::ChunkSize,
            hex_count: 0,
            total_read: 0,
            total_overhead: 0,
        }
    }
}

impl ChunkedDecoder {
    pub fn new(consume_trailer: bool) -> Self {
        Self {
            consume_trailer,
            ..Self::default()
        }
    }
    pub fn state(&self) -> ChunkState {
        self.state
    }
    pub fn hex_count(&self) -> usize {
        self.hex_count
    }
    pub fn total_read(&self) -> usize {
        self.total_read
    }
    pub fn total_overhead(&self) -> usize {
        self.total_overhead
    }
    pub fn is_in_data(&self) -> bool {
        self.state == ChunkState::ChunkData
    }

    /// Decode one input segment in place. Decoded bytes are compacted to the
    /// front; any complete-call encoded remainder follows them.
    pub fn decode(&mut self, buffer: &mut Vec<u8>) -> ChunkedOutcome {
        let input_len = buffer.len();
        self.total_read += input_len;
        let mut src = 0;
        let mut dst = 0;
        let mut code = -2;
        'decoder: loop {
            match self.state {
                ChunkState::ChunkSize => {
                    loop {
                        if src == input_len {
                            break 'decoder;
                        }
                        if let Some(value) = decode_hex(buffer[src]) {
                            if self.hex_count == size_of::<usize>() * 2 {
                                code = -1;
                                break 'decoder;
                            }
                            self.bytes_left_in_chunk = self
                                .bytes_left_in_chunk
                                .wrapping_mul(16)
                                .wrapping_add(value);
                            self.hex_count += 1;
                            src += 1;
                            continue;
                        }
                        if self.hex_count == 0 {
                            code = -1;
                            break 'decoder;
                        }
                        if !matches!(buffer[src], b' ' | b'\t' | b';' | b'\n' | b'\r') {
                            code = -1;
                            break 'decoder;
                        }
                        break;
                    }
                    self.hex_count = 0;
                    self.state = ChunkState::ChunkExtension;
                }
                ChunkState::ChunkExtension => {
                    loop {
                        if src == input_len {
                            break 'decoder;
                        }
                        if buffer[src] == b'\r' {
                            break;
                        }
                        if buffer[src] == b'\n' {
                            code = -1;
                            break 'decoder;
                        }
                        src += 1;
                    }
                    src += 1;
                    self.state = ChunkState::ChunkHeaderExpectLf;
                }
                ChunkState::ChunkHeaderExpectLf => {
                    if src == input_len {
                        break 'decoder;
                    }
                    if buffer[src] != b'\n' {
                        code = -1;
                        break 'decoder;
                    }
                    src += 1;
                    if self.bytes_left_in_chunk == 0 {
                        if self.consume_trailer {
                            self.state = ChunkState::TrailersLineHead;
                        } else {
                            code = (input_len - src) as isize;
                            break 'decoder;
                        }
                    } else {
                        self.state = ChunkState::ChunkData;
                    }
                }
                ChunkState::ChunkData => {
                    let available = input_len - src;
                    if available < self.bytes_left_in_chunk {
                        buffer.copy_within(src..input_len, dst);
                        src += available;
                        dst += available;
                        self.bytes_left_in_chunk -= available;
                        break 'decoder;
                    }
                    buffer.copy_within(src..src + self.bytes_left_in_chunk, dst);
                    src += self.bytes_left_in_chunk;
                    dst += self.bytes_left_in_chunk;
                    self.bytes_left_in_chunk = 0;
                    self.state = ChunkState::ChunkDataExpectCr;
                }
                ChunkState::ChunkDataExpectCr => {
                    if src == input_len {
                        break 'decoder;
                    }
                    if buffer[src] != b'\r' {
                        code = -1;
                        break 'decoder;
                    }
                    src += 1;
                    self.state = ChunkState::ChunkDataExpectLf;
                }
                ChunkState::ChunkDataExpectLf => {
                    if src == input_len {
                        break 'decoder;
                    }
                    if buffer[src] != b'\n' {
                        code = -1;
                        break 'decoder;
                    }
                    src += 1;
                    self.state = ChunkState::ChunkSize;
                }
                ChunkState::TrailersLineHead => {
                    loop {
                        if src == input_len {
                            break 'decoder;
                        }
                        if buffer[src] != b'\r' {
                            break;
                        }
                        src += 1;
                    }
                    if buffer[src] == b'\n' {
                        src += 1;
                        code = (input_len - src) as isize;
                        break 'decoder;
                    }
                    src += 1;
                    self.state = ChunkState::TrailersLineMiddle;
                }
                ChunkState::TrailersLineMiddle => {
                    loop {
                        if src == input_len {
                            break 'decoder;
                        }
                        if buffer[src] == b'\n' {
                            break;
                        }
                        src += 1;
                    }
                    src += 1;
                    self.state = ChunkState::TrailersLineHead;
                }
            }
        }
        if dst != src {
            buffer.copy_within(src..input_len, dst);
        }
        let remaining = if code >= 0 { code as usize } else { 0 };
        buffer.truncate(dst + remaining);
        if code == -2 {
            self.total_overhead += input_len - dst;
            if self.total_overhead >= 102400
                && self.total_read - self.total_overhead < self.total_read / 4
            {
                code = -1;
            }
        }
        ChunkedOutcome {
            code,
            decoded: dst,
            remaining,
        }
    }
}

fn decode_hex(byte: u8) -> Option<usize> {
    match byte {
        b'0'..=b'9' => Some((byte - b'0') as usize),
        b'a'..=b'f' => Some((byte - b'a' + 10) as usize),
        b'A'..=b'F' => Some((byte - b'A' + 10) as usize),
        _ => None,
    }
}
