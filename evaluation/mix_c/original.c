/* A small keyed checksum over bytes. One JSON request per line on stdin, one answer per line. */
#define _POSIX_C_SOURCE 199309L
#include <ctype.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

uint32_t mix(const uint8_t *data, size_t n, uint32_t key) {
    uint32_t h = key ^ 0x9e3779b9u;
    uint8_t carry = 7;
    for (size_t i = 0; i < n; i++) {
        carry += data[i] * 3;
        h += (uint32_t)carry << (i % 4 * 8);
        h = (h << 13) | (h >> 19);
        h = h * 5u + 0xe6546b64u;
        if ((int8_t)data[i] < 0) h -= i;
    }
    h ^= (uint32_t)n;
    h ^= h >> 16;
    h *= 0x85ebca6bu;
    return h ^ (h >> 13);
}

/* Reads `[[1,2,3],5]` at *s and moves *s behind it. */
static uint32_t one(char **s, uint8_t *buf, size_t *n) {
    *n = 0;
    *s = strchr(*s, '[') + 1;
    *s = strchr(*s, '[') + 1;
    for (;;) {
        while (**s == ' ' || **s == ',') ++*s;
        if (**s == ']') { ++*s; break; }
        buf[(*n)++] = (uint8_t)strtoul(*s, s, 10);
    }
    while (!isdigit((unsigned char)**s)) ++*s;
    uint32_t key = (uint32_t)strtoul(*s, s, 10);
    *s = strchr(*s, ']') + 1;
    return key;
}

int main(void) {
    size_t cap = 1 << 26;
    char *line = malloc(cap);
    static uint8_t bytes[1 << 24];
    static struct { size_t at, n; uint32_t key; } cases[1 << 16];
    while (fgets(line, (int)cap, stdin)) {
        char *s = strchr(line, '['), *reps = strstr(line, "\"reps\"");
        if (strstr(line, "\"bench\"")) {
            size_t count = 0, used = 0;
            s++;
            while (*s == '[' || *s == ',' || *s == ' ') {
                if (*s != '[') { s++; continue; }
                cases[count].at = used;
                cases[count].key = one(&s, bytes + used, &cases[count].n);
                used += cases[count++].n;
            }
            long n = strtol(strchr(reps, ':') + 1, NULL, 10);
            struct timespec a, b;
            volatile uint32_t sink = 0;
            clock_gettime(CLOCK_MONOTONIC, &a);
            for (long r = 0; r < n; r++)
                for (size_t i = 0; i < count; i++) sink += mix(bytes + cases[i].at, cases[i].n, cases[i].key);
            clock_gettime(CLOCK_MONOTONIC, &b);
            printf("{\"ns\":%lld}\n", (b.tv_sec - a.tv_sec) * 1000000000LL + (b.tv_nsec - a.tv_nsec));
        } else {
            size_t n;
            uint32_t key = one(&s, bytes, &n);
            printf("{\"ok\":%u}\n", mix(bytes, n, key));
        }
        fflush(stdout);
    }
    return 0;
}
