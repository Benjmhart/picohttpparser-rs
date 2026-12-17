#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ParseStatus {
    Complete(usize),
    Incomplete,
    Invalid,
}

impl ParseStatus {
    pub const fn code(self) -> isize {
        match self {
            Self::Complete(consumed) => consumed as isize,
            Self::Incomplete => -2,
            Self::Invalid => -1,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Header<'a> {
    /// `None` represents C's NULL name for an obs-fold continuation line.
    pub name: Option<&'a [u8]>,
    pub value: &'a [u8],
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Request<'a> {
    pub method: Option<&'a [u8]>,
    pub path: Option<&'a [u8]>,
    pub minor_version: i32,
    pub headers: Vec<Header<'a>>,
    pub status: ParseStatus,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Response<'a> {
    pub minor_version: i32,
    pub status_code: i32,
    pub message: Option<&'a [u8]>,
    pub headers: Vec<Header<'a>>,
    pub status: ParseStatus,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HeaderParse<'a> {
    pub headers: Vec<Header<'a>>,
    pub status: ParseStatus,
}

/// Parses an HTTP request, accepting at most `max_headers` header lines.
///
/// As in C, folded continuation lines each consume a header slot. If another
/// header line remains after the limit is reached, the result is `Invalid`.
pub fn parse_request(input: &[u8], last_len: usize, max_headers: usize) -> Request<'_> {
    let mut result = Request {
        method: None,
        path: None,
        minor_version: -1,
        headers: Vec::new(),
        status: ParseStatus::Invalid,
    };
    if last_len != 0 {
        if let ParseStatus::Complete(_) = is_complete(input, last_len) {
        } else {
            result.status = ParseStatus::Incomplete;
            return result;
        }
    }
    let mut cursor = 0;
    if input.is_empty() {
        result.status = ParseStatus::Incomplete;
        return result;
    }
    match input[0] {
        b'\r' => {
            cursor = 1;
            if !expect_lf(input, &mut cursor) {
                result.status = incomplete_or_invalid(input, cursor);
                return result;
            }
        }
        b'\n' => cursor = 1,
        _ => {}
    }
    let (method, next) = match parse_token(input, cursor, b' ') {
        Ok(parsed) => parsed,
        Err(status) => {
            result.status = status;
            return result;
        }
    };
    result.method = Some(method);
    let mut cursor = next;
    loop {
        if cursor >= input.len() {
            result.status = ParseStatus::Incomplete;
            return result;
        }
        if input[cursor] != b' ' {
            break;
        }
        cursor += 1;
    }
    let (path, next) = match advance_token(input, cursor) {
        Ok(parsed) => parsed,
        Err(status) => {
            result.status = status;
            return result;
        }
    };
    result.path = Some(path);
    let mut cursor = next;
    loop {
        if cursor >= input.len() {
            result.status = ParseStatus::Incomplete;
            return result;
        }
        if input[cursor] != b' ' {
            break;
        }
        cursor += 1;
    }
    if method.is_empty() || path.is_empty() {
        result.status = ParseStatus::Invalid;
        return result;
    }
    let (minor, next) = match parse_http_version(input, cursor) {
        Ok(parsed) => parsed,
        Err(status) => {
            result.status = status;
            return result;
        }
    };
    result.minor_version = minor;
    let mut cursor = next;
    if cursor >= input.len() {
        result.status = ParseStatus::Incomplete;
        return result;
    }
    match input[cursor] {
        b'\r' => {
            cursor += 1;
            if !expect_lf(input, &mut cursor) {
                result.status = incomplete_or_invalid(input, cursor);
                return result;
            }
        }
        b'\n' => cursor += 1,
        _ => {
            result.status = ParseStatus::Invalid;
            return result;
        }
    }
    result.status = parse_headers_into(input, cursor, max_headers, &mut result.headers);
    result
}

/// Parses an HTTP response, accepting at most `max_headers` header lines.
///
/// As in C, folded continuation lines each consume a header slot. If another
/// header line remains after the limit is reached, the result is `Invalid`.
pub fn parse_response(input: &[u8], last_len: usize, max_headers: usize) -> Response<'_> {
    let mut result = Response {
        minor_version: -1,
        status_code: 0,
        message: None,
        headers: Vec::new(),
        status: ParseStatus::Invalid,
    };
    if last_len != 0 {
        if let ParseStatus::Complete(_) = is_complete(input, last_len) {
        } else {
            result.status = ParseStatus::Incomplete;
            return result;
        }
    }
    let (minor, mut cursor) = match parse_http_version(input, 0) {
        Ok(parsed) => parsed,
        Err(status) => {
            result.status = status;
            return result;
        }
    };
    result.minor_version = minor;
    if cursor >= input.len() {
        result.status = ParseStatus::Incomplete;
        return result;
    }
    if input[cursor] != b' ' {
        result.status = ParseStatus::Invalid;
        return result;
    }
    loop {
        cursor += 1;
        if cursor >= input.len() {
            result.status = ParseStatus::Incomplete;
            return result;
        }
        if input[cursor] != b' ' {
            break;
        }
    }
    if input.len() - cursor < 4 {
        result.status = ParseStatus::Incomplete;
        return result;
    }
    if !(b'1'..=b'5').contains(&input[cursor]) {
        result.status = ParseStatus::Invalid;
        return result;
    }
    result.status_code = (input[cursor] - b'0') as i32 * 100;
    if !input[cursor + 1].is_ascii_digit() {
        result.status = ParseStatus::Invalid;
        return result;
    }
    result.status_code += (input[cursor + 1] - b'0') as i32 * 10;
    if !input[cursor + 2].is_ascii_digit() {
        result.status = ParseStatus::Invalid;
        return result;
    }
    result.status_code += (input[cursor + 2] - b'0') as i32;
    cursor += 3;
    let (mut message, next) = match token_to_eol(input, cursor) {
        Ok(parsed) => parsed,
        Err(status) => {
            result.status = status;
            return result;
        }
    };
    cursor = next;
    if !message.is_empty() && message[0] != b' ' {
        result.message = Some(message);
        result.status = ParseStatus::Invalid;
        return result;
    }
    while message.first() == Some(&b' ') {
        message = &message[1..];
    }
    result.message = Some(message);
    result.status = parse_headers_into(input, cursor, max_headers, &mut result.headers);
    result
}

/// Parses standalone headers, accepting at most `max_headers` header lines.
///
/// As in C, folded continuation lines each consume a header slot. If another
/// header line remains after the limit is reached, the result is `Invalid`.
pub fn parse_headers(input: &[u8], last_len: usize, max_headers: usize) -> HeaderParse<'_> {
    let mut result = HeaderParse {
        headers: Vec::new(),
        status: ParseStatus::Invalid,
    };
    if last_len != 0 {
        if let ParseStatus::Complete(_) = is_complete(input, last_len) {
        } else {
            result.status = ParseStatus::Incomplete;
            return result;
        }
    }
    result.status = parse_headers_into(input, 0, max_headers, &mut result.headers);
    result
}

fn parse_headers_into<'a>(
    input: &'a [u8],
    mut cursor: usize,
    max_headers: usize,
    output: &mut Vec<Header<'a>>,
) -> ParseStatus {
    loop {
        if cursor >= input.len() {
            return ParseStatus::Incomplete;
        }
        match input[cursor] {
            b'\r' => {
                cursor += 1;
                if !expect_lf(input, &mut cursor) {
                    return incomplete_or_invalid(input, cursor);
                }
                return ParseStatus::Complete(cursor);
            }
            b'\n' => return ParseStatus::Complete(cursor + 1),
            _ => {}
        }
        if output.len() == max_headers {
            return ParseStatus::Invalid;
        }
        let mut name = None;
        if !(!output.is_empty() && matches!(input[cursor], b' ' | b'\t')) {
            let (parsed, next) = match parse_token(input, cursor, b':') {
                Ok(parsed) => parsed,
                Err(status) => return status,
            };
            if parsed.is_empty() {
                return ParseStatus::Invalid;
            }
            name = Some(parsed);
            cursor = next + 1;
            loop {
                if cursor >= input.len() {
                    return ParseStatus::Incomplete;
                }
                if !matches!(input[cursor], b' ' | b'\t') {
                    break;
                }
                cursor += 1;
            }
        }
        let (value, next) = match token_to_eol(input, cursor) {
            Ok(parsed) => parsed,
            Err(status) => return status,
        };
        cursor = next;
        let mut end = value.len();
        while end > 0 && matches!(value[end - 1], b' ' | b'\t') {
            end -= 1;
        }
        output.push(Header {
            name,
            value: &value[..end],
        });
    }
}

fn parse_token(input: &[u8], start: usize, next_char: u8) -> Result<(&[u8], usize), ParseStatus> {
    let mut cursor = start;
    while cursor < input.len() {
        if input[cursor] == next_char {
            return Ok((&input[start..cursor], cursor));
        }
        if !is_token_char(input[cursor]) {
            return Err(ParseStatus::Invalid);
        }
        cursor += 1;
    }
    Err(ParseStatus::Incomplete)
}

fn is_token_char(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&byte)
}

fn advance_token(input: &[u8], start: usize) -> Result<(&[u8], usize), ParseStatus> {
    let mut cursor = start;
    while cursor < input.len() && input[cursor] != b' ' {
        if (input[cursor] < 0x20 || input[cursor] == 0x7f) && input[cursor] < 0x80 {
            return Err(ParseStatus::Invalid);
        }
        cursor += 1;
    }
    if cursor >= input.len() {
        Err(ParseStatus::Incomplete)
    } else {
        Ok((&input[start..cursor], cursor))
    }
}

fn parse_http_version(input: &[u8], start: usize) -> Result<(i32, usize), ParseStatus> {
    if input.len() - start < 9 {
        return Err(ParseStatus::Incomplete);
    }
    if &input[start..start + 7] != b"HTTP/1." {
        return Err(ParseStatus::Invalid);
    }
    let byte = input[start + 7];
    if !byte.is_ascii_digit() {
        return Err(ParseStatus::Invalid);
    }
    Ok(((byte - b'0') as i32, start + 8))
}

fn token_to_eol(input: &[u8], start: usize) -> Result<(&[u8], usize), ParseStatus> {
    let mut cursor = start;
    while cursor < input.len() {
        let byte = input[cursor];
        if (byte < 0x20 && byte != b'\t') || byte == 0x7f {
            if byte == b'\r' {
                if cursor + 1 >= input.len() {
                    return Err(ParseStatus::Incomplete);
                }
                if input[cursor + 1] != b'\n' {
                    return Err(ParseStatus::Invalid);
                }
                return Ok((&input[start..cursor], cursor + 2));
            }
            if byte == b'\n' {
                return Ok((&input[start..cursor], cursor + 1));
            }
            return Err(ParseStatus::Invalid);
        }
        cursor += 1;
    }
    Err(ParseStatus::Incomplete)
}

fn expect_lf(input: &[u8], cursor: &mut usize) -> bool {
    if *cursor >= input.len() {
        return false;
    }
    if input[*cursor] != b'\n' {
        return false;
    }
    *cursor += 1;
    true
}

fn incomplete_or_invalid(input: &[u8], cursor: usize) -> ParseStatus {
    if cursor >= input.len() {
        ParseStatus::Incomplete
    } else {
        ParseStatus::Invalid
    }
}

fn is_complete(input: &[u8], last_len: usize) -> ParseStatus {
    let mut cursor = last_len.saturating_sub(3);
    let mut count = 0;
    while cursor < input.len() {
        match input[cursor] {
            b'\r' => {
                cursor += 1;
                if cursor >= input.len() {
                    return ParseStatus::Incomplete;
                }
                if input[cursor] != b'\n' {
                    return ParseStatus::Invalid;
                }
                cursor += 1;
                count += 1;
            }
            b'\n' => {
                cursor += 1;
                count += 1;
            }
            _ => {
                cursor += 1;
                count = 0;
            }
        }
        if count == 2 {
            return ParseStatus::Complete(cursor);
        }
    }
    ParseStatus::Incomplete
}
