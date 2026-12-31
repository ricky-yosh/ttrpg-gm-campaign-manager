#import <AppKit/AppKit.h>
#include <stdint.h>

static NSWindow *testWindow;

void cgm_test_set_route_window(NSWindow *window) { testWindow = window; }

void *blood_mac_nswindow(uint64_t handle) {
    return handle == 71 ? (__bridge void *)testWindow : NULL;
}
