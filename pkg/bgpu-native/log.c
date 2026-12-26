// What Blood has nothing for: state of the whole program, which is who hears of the log and from which level on, and how to end it.
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

typedef struct { const char *data; size_t length; } StringView;
typedef struct { void (*callback)(uint32_t level, StringView message, void *userdata); void *userdata; } Listener;
static uint32_t LEVEL;
static Listener *LISTENER;

uint32_t bgpu_native_log_level(void) { return __atomic_load_n(&LEVEL, __ATOMIC_ACQUIRE); }
void bgpu_native_set_log_level(uint32_t level) { __atomic_store_n(&LEVEL, level, __ATOMIC_RELEASE); }

// Both change at once, for threads that log meanwhile. Those may still have the last one, so it is never freed.
void bgpu_native_set_log_callback(void (*callback)(uint32_t, StringView, void *), void *userdata) {
    Listener *l = malloc(sizeof *l);
    if (!l) return;
    l->callback = callback;
    l->userdata = userdata;
    __atomic_store_n(&LISTENER, l, __ATOMIC_RELEASE);
}
void bgpu_native_log(uint32_t level, const char *message, size_t length) {
    Listener *l = __atomic_load_n(&LISTENER, __ATOMIC_ACQUIRE);
    if (l && l->callback) l->callback(level, (StringView){ message, length }, l->userdata);
}
void bgpu_native_stop(const char *message, size_t length) {
    fprintf(stderr, "bgpu-native: %.*s\n", (int)length, message);
    abort();
}
