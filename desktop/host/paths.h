// UI thread only. Window handles are opaque Blood UI handles. A native drop
// is handed to the scene as logical coordinates and NUL-separated UTF-8 paths.
#pragma once
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#define MAX_PATH_BYTES (16u * 1024u * 1024u)
typedef struct PathDrop {
    struct PathDrop *next;
    uint64_t host;
    float x, y;
    size_t size;
    uint8_t bytes[];
} PathDrop;
static PathDrop *first, *last;
static size_t queued;

static PathDrop *paths_new(uint64_t host, float x, float y, size_t n) {
    if (!n || n > MAX_PATH_BYTES - queued) return NULL;
    PathDrop *d = calloc(1, sizeof(*d) + n);
    if (d) { d->host = host; d->x = x; d->y = y; d->size = n; }
    return d;
}
static void paths_send(PathDrop *d) {
    if (last) last->next = d;
    else first = d;
    last = d;
    queued += d->size;
}
static void paths_pop(void) {
    PathDrop *d = first;
    first = d->next;
    if (!first) last = NULL;
    queued -= d->size;
    free(d);
}
uint64_t measure_ui_paths(uint64_t host, float *x, float *y, uint8_t *out, uint64_t len) {
    while (first && first->host != host) paths_pop();
    if (!first) return 0;
    uint64_t n = first->size;
    if (out && len >= n) {
        memcpy(out, first->bytes, n);
        *x = first->x;
        *y = first->y;
        paths_pop();
    }
    return n;
}
void measure_ui_clear(void) {
    while (first) paths_pop();
}
