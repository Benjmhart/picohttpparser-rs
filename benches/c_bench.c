#define _POSIX_C_SOURCE 200809L
#include "picohttpparser.h"

#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

static volatile uint64_t checksum;
static double now_seconds(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec + t.tv_nsec / 1e9; }
static char *read_file(const char *path, size_t *length) {
    FILE *file = fopen(path, "rb"); char *data;
    if (!file) return NULL;
    if (fseek(file, 0, SEEK_END)) return NULL;
    *length = (size_t)ftell(file);
    if (fseek(file, 0, SEEK_SET)) return NULL;
    data = malloc(*length + 1);
    if (!data) return NULL;
    if (fread(data, 1, *length, file) != *length) return NULL;
    data[*length] = 0; fclose(file); return data;
}
static uint64_t header_checksum(const struct phr_header *headers, size_t count) {
    size_t i, sum = 0;
    for (i = 0; i < count; ++i) sum += headers[i].name_len + headers[i].value_len;
    return sum;
}
static void request_bench(const char *input, size_t len, size_t iterations, size_t samples) {
    size_t sample;
    for (sample = 0; sample < samples; ++sample) {
        size_t i; double start = now_seconds(); checksum = 0;
        for (i = 0; i < iterations; ++i) {
            const char *method, *path; size_t method_len, path_len, count = 64;
            struct phr_header headers[64]; int minor;
            int ret = phr_parse_request(input, len, &method, &method_len, &path, &path_len, &minor, headers, &count, 0);
            checksum += (unsigned)ret + method_len + path_len + (unsigned)minor + (unsigned)count + header_checksum(headers, count);
        }
        printf("c,request,%.9f,%zu,%" PRIu64 "\n", now_seconds() - start, iterations, checksum);
    }
}
static void response_bench(const char *input, size_t len, size_t iterations, size_t samples) {
    size_t sample;
    for (sample = 0; sample < samples; ++sample) {
        size_t i; double start = now_seconds(); checksum = 0;
        for (i = 0; i < iterations; ++i) {
            const char *msg; size_t msg_len, count = 64; struct phr_header headers[64]; int minor, status;
            int ret = phr_parse_response(input, len, &minor, &status, &msg, &msg_len, headers, &count, 0);
            checksum += (unsigned)ret + (unsigned)minor + (unsigned)status + msg_len + (unsigned)count + header_checksum(headers, count);
        }
        printf("c,response,%.9f,%zu,%" PRIu64 "\n", now_seconds() - start, iterations, checksum);
    }
}
static void chunk_bench(const char *input, size_t len, size_t iterations, size_t samples) {
    size_t sample;
    for (sample = 0; sample < samples; ++sample) {
        size_t i; double start = now_seconds(); checksum = 0;
        for (i = 0; i < iterations; ++i) {
            char *work = malloc(len); size_t bufsz = len; struct phr_chunked_decoder decoder = {0}; ssize_t ret;
            decoder.consume_trailer = 1;
            memcpy(work, input, len);
            ret = phr_decode_chunked(&decoder, work, &bufsz);
            checksum += (uint64_t)ret + bufsz + decoder._total_read + decoder._total_overhead;
            if (bufsz) checksum += (unsigned char)work[0] + (unsigned char)work[bufsz - 1];
            free(work);
        }
        printf("c,chunked,%.9f,%zu,%" PRIu64 "\n", now_seconds() - start, iterations, checksum);
    }
}
int main(int argc, char **argv) {
    size_t iterations, samples, request_len, response_len, chunk_len;
    char *request, *response, *chunk;
    if (argc != 3) return 2;
    iterations = strtoull(argv[1], NULL, 10); samples = strtoull(argv[2], NULL, 10);
    request = read_file("benches/request.txt", &request_len);
    response = read_file("benches/response.txt", &response_len);
    chunk = read_file("benches/chunked.txt", &chunk_len);
    if (!request || !response || !chunk || !iterations || !samples) return 3;
    request_bench(request, request_len, iterations, samples);
    response_bench(response, response_len, iterations, samples);
    chunk_bench(chunk, chunk_len, iterations, samples);
    free(request); free(response); free(chunk); return 0;
}
