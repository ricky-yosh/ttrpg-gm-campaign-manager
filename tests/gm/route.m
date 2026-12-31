#include <stdint.h>

int32_t cgm_route_bind_private(uint64_t handle, uint64_t generation) {
    return handle != 0 && generation != 0;
}

void cgm_route_release(uint64_t handle, uint64_t generation) {
    (void)handle;
    (void)generation;
}

int32_t cgm_route_available(uint64_t handle, uint64_t generation) {
    return handle != 0 && generation != 0;
}

uint32_t cgm_route_preferences(void) {
    return 0;
}

void cgm_route_hide(void) {}

void cgm_route_close(void) {}

#ifdef __APPLE__
void *cgm_route_private_window(uint64_t handle, uint64_t generation) {
    (void)handle;
    (void)generation;
    return 0;
}
#else
uint64_t cgm_route_link_actions(uint64_t handle, uint64_t generation, uint64_t editor,
                                const uint64_t *nodes, uint64_t count) {
    (void)handle;
    (void)generation;
    (void)editor;
    (void)nodes;
    (void)count;
    return 0;
}
#endif
