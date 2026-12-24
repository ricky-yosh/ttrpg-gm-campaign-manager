// Only the headless GM test links these display facts. The audience is a
// lab receiver on an inherited socket. No physical window can be placed.
#include <stdint.h>

// Distribution checks reject cgm_test_ in executable bytes, even after stripping.
__attribute__((used)) static const char test_only[] = "cgm_test_gm_route";

typedef struct {
    uint32_t id;
    int32_t x, y, width, height, scale, flags;
} Screen;

uint64_t cgm_route_screens(Screen *out, uint64_t capacity) {
    if (capacity != 2) return 0;
    out[0] = (Screen){1, 0, 0, 1920, 1080, 2, 3};
    out[1] = (Screen){2, 1920, 0, 1280, 720, 1, 2};
    return 1;
}

int32_t cgm_route_window(uint64_t revision, uint32_t display, int32_t kind, int32_t visible) {
    return revision == 1 && display == 1 && kind == 2 && (visible == 0 || visible == 1);
}

void cgm_route_hide(void) {}
void cgm_route_close(void) {}
