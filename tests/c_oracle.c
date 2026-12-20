#define _POSIX_C_SOURCE 200809L
#include "picohttpparser.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static int hex_digit(char c) { return c >= '0' && c <= '9' ? c - '0' : c >= 'a' && c <= 'f' ? c - 'a' + 10 : c >= 'A' && c <= 'F' ? c - 'A' + 10 : -1; }
static char *decode(const char *text, size_t *length) {
    size_t digits = strlen(text), i; char *out;
    if (!strcmp(text, "-")) digits = 0;
    if (digits % 2) return NULL;
    *length = digits / 2; out = (char *)malloc(*length + 1); if (!out) return NULL;
    for (i = 0; i < *length; ++i) {
        int hi = hex_digit(text[i * 2]), lo = hex_digit(text[i * 2 + 1]);
        if (hi < 0 || lo < 0) { free(out); return NULL; }
        out[i] = (char)((hi << 4) | lo);
    }
    out[*length] = 0; return out;
}
static void hex(const char *data, size_t len) {
    static const char digits[] = "0123456789abcdef"; size_t i;
    if (!data) { fputs("NULL", stdout); return; }
    if (!len) { putchar('-'); return; }
    for (i = 0; i < len; ++i) {
        unsigned char c = (unsigned char)data[i]; putchar(digits[c >> 4]); putchar(digits[c & 15]);
    }
}
static void print_headers(const struct phr_header *headers, size_t count) {
    size_t i;
    printf("%zu", count);
    for (i = 0; i < count; ++i) {
        putchar(';'); hex(headers[i].name, headers[i].name_len); putchar(':'); hex(headers[i].value, headers[i].value_len);
    }
}
static struct phr_header *new_headers(size_t count) {
    struct phr_header *headers = malloc((count ? count : 1) * sizeof(*headers));
    if (!headers) { fputs("header allocation failed\n", stderr); exit(2); }
    return headers;
}
static void request(char *line) {
    char *limit = strchr(line, ' ') + 1, *encoded = strchr(limit, ' ') + 1;
    size_t last_len = (size_t)strtoull(line, NULL, 10), max_headers = (size_t)strtoull(limit, NULL, 10), len;
    char *input = decode(encoded, &len); const char *method, *path;
    size_t method_len, path_len, num_headers = max_headers; int minor, ret;
    struct phr_header *headers = new_headers(max_headers);
    ret = phr_parse_request(input, len, &method, &method_len, &path, &path_len, &minor, headers, &num_headers, last_len);
    printf("R %d ", ret); hex(method, method_len); putchar(' '); hex(path, path_len);
    printf(" %d ", minor); print_headers(headers, num_headers); putchar('\n'); free(headers); free(input);
}
static void response(char *line) {
    char *limit = strchr(line, ' ') + 1, *encoded = strchr(limit, ' ') + 1;
    size_t last_len = (size_t)strtoull(line, NULL, 10), max_headers = (size_t)strtoull(limit, NULL, 10), len;
    char *input = decode(encoded, &len); const char *msg;
    size_t msg_len, num_headers = max_headers; int minor, status, ret;
    struct phr_header *headers = new_headers(max_headers);
    ret = phr_parse_response(input, len, &minor, &status, &msg, &msg_len, headers, &num_headers, last_len);
    printf("S %d %d %d ", ret, minor, status); hex(msg, msg_len); putchar(' '); print_headers(headers, num_headers); putchar('\n');
    free(headers); free(input);
}
static void headers_only(char *line) {
    char *limit = strchr(line, ' ') + 1, *encoded = strchr(limit, ' ') + 1;
    size_t last_len = (size_t)strtoull(line, NULL, 10), max_headers = (size_t)strtoull(limit, NULL, 10), len;
    char *input = decode(encoded, &len); size_t num_headers = max_headers; int ret;
    struct phr_header *headers = new_headers(max_headers);
    ret = phr_parse_headers(input, len, headers, &num_headers, last_len);
    printf("H %d ", ret); print_headers(headers, num_headers); putchar('\n'); free(headers); free(input);
}
static void chunk_snapshot(ssize_t ret, const char *buf, size_t bufsz, const struct phr_chunked_decoder *decoder, const char *decoded, size_t decoded_len) {
    printf("C %zd ", ret); hex(decoded, decoded_len); putchar(' ');
    if (ret >= 0) hex(buf + bufsz, (size_t)ret); else putchar('-');
    printf(" %d %zu %zu %zu %zu\n", (int)decoder->_state, decoder->bytes_left_in_chunk, (size_t)decoder->_hex_count, decoder->_total_read, decoder->_total_overhead);
}
static void chunk(char *line, int per_byte) {
    int consume = atoi(line); size_t len; char *input = decode(strchr(line, ' ') + 1, &len);
    struct phr_chunked_decoder decoder = {0}; decoder.consume_trailer = consume;
    if (!per_byte) {
        size_t bufsz = len; ssize_t ret = phr_decode_chunked(&decoder, input, &bufsz);
        chunk_snapshot(ret, input, bufsz, &decoder, input, bufsz);
    } else {
        size_t i, decoded_len = 0, remaining = 0; ssize_t ret = -2;
        char *decoded = malloc(len + 1), *remaining_buf = NULL;
        for (i = 0; i < len; ++i) {
            size_t bufsz = 1; ret = phr_decode_chunked(&decoder, input + i, &bufsz);
            memcpy(decoded + decoded_len, input + i, bufsz); decoded_len += bufsz;
            if (i + 1 == len) {
                if (ret >= 0) { remaining = (size_t)ret; remaining_buf = malloc(remaining + 1); memcpy(remaining_buf, input + i + 1 - remaining, remaining); }
            }
        }
        chunk_snapshot(ret, remaining_buf, remaining, &decoder, decoded, decoded_len);
        free(decoded); free(remaining_buf);
    }
    free(input);
}
int main(void) {
    char *line = NULL; size_t cap = 0; ssize_t got;
    setvbuf(stdout, NULL, _IOLBF, 0);
    while ((got = getline(&line, &cap, stdin)) >= 0) {
        while (got > 0 && (line[got - 1] == '\n' || line[got - 1] == '\r')) line[--got] = 0;
        if (!strncmp(line, "request ", 8)) request(line + 8);
        else if (!strncmp(line, "response ", 9)) response(line + 9);
        else if (!strncmp(line, "headers ", 8)) headers_only(line + 8);
        else if (!strncmp(line, "chunkbytes ", 11)) chunk(line + 11, 1);
        else if (!strncmp(line, "chunk ", 6)) chunk(line + 6, 0);
        else puts("E command");
    }
    free(line); return ferror(stdin) ? 3 : 0;
}
