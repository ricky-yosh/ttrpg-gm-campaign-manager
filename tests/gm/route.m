// Only the disposable GM probe supplies display facts. The receiver is a lab
// socket, and all Rune surfaces in this build are offscreen.
#include <stdint.h>
#include <string.h>

__attribute__((used)) static const char test_only[] = "cgm_test_gm_route";

typedef struct {
    uint32_t id;
    int32_t x, y, width, height, scale, flags, rotation, pixelWidth, pixelHeight;
    uint32_t uuid[4], session;
    int32_t role;
} Screen;
_Static_assert(sizeof(Screen) == 64, "routing.Screen");

uint64_t cgm_route_screens(Screen *out, uint64_t capacity) {
    if (capacity != 3) return 0;
    out[0] = (Screen){1, 0, 0, 1920, 1080, 2, 3, 0, 3840, 2160, {1,2,3,4}, 1, 1};
    out[1] = (Screen){2, 1920, 0, 1280, 720, 1, 2, 0, 1280, 720, {5,6,7,8}, 1, 2};
    return 1;
}

int32_t cgm_route_setup(uint64_t revision, uint64_t handle) {
    return revision == 1 && handle;
}

int32_t cgm_route_bind(uint64_t revision, uint64_t handle, uint64_t generation, uint32_t display,
                       int32_t player, int32_t x, int32_t y, int32_t width, int32_t height) {
    (void)x; (void)y; (void)width; (void)height;
    return revision == 1 && handle && generation && display == 1 && !player;
}

int32_t cgm_route_restore(uint64_t revision, uint64_t handle, uint64_t generation, uint32_t display,
                          int32_t x, int32_t y, int32_t width, int32_t height) {
    return cgm_route_bind(revision, handle, generation, display, 0, x, y, width, height);
}

int32_t cgm_route_assign(uint64_t revision, uint32_t display, int32_t role) {
    (void)revision; (void)display; (void)role;
    return 0;
}

int32_t cgm_route_window(uint64_t revision, uint32_t display, int32_t visible) {
    return revision == 1 && display == 0 && (visible == 0 || visible == 1);
}

uint64_t cgm_route_name(uint64_t revision, uint32_t id, uint8_t *out, uint64_t capacity) {
    if (revision != 1 || id < 1 || id > 2 || capacity < 9) return 0;
    memcpy(out, id == 1 ? "GM screen" : "Projector", 9);
    return 9;
}

uint32_t cgm_route_location(uint64_t handle, uint64_t generation, int32_t *out, uint64_t count) {
    (void)handle; (void)generation; (void)out; (void)count;
    return 0;
}

int32_t cgm_route_session_lost(void) { return 0; }
int32_t cgm_route_available(uint64_t handle, uint64_t generation) { return handle && generation; }

void *cgm_route_private_window(uint64_t handle, uint64_t generation) {
    (void)handle; (void)generation;
    return NULL;
}

void cgm_route_release(uint64_t handle, uint64_t generation) { (void)handle; (void)generation; }
uint32_t cgm_route_preferences(void) { return 0; }
void cgm_route_hide(void) {}
void cgm_route_close(void) {}
