#import <AppKit/AppKit.h>

extern int32_t cgm_route_bind_private(uint64_t handle, uint64_t generation);
extern int32_t cgm_route_available(uint64_t handle, uint64_t generation);
extern void cgm_route_release(uint64_t handle, uint64_t generation);
extern void cgm_route_close(void);

static NSWindow *testWindow;

void *blood_mac_nswindow(uint64_t handle) {
    return handle == 71 ? (__bridge void *)testWindow : NULL;
}

static bool staysParked(NSWindow *window, NSRect parked) {
    [window setFrame:parked display:NO];
    NSWindow *keyBefore = NSApp.keyWindow;
    NSWindow *mainBefore = NSApp.mainWindow;
    NSArray<NSWindow *> *orderedBefore = NSApp.orderedWindows;
    BOOL activeBefore = NSApp.isActive;
    BOOL visibleBefore = window.visible;
    if (!cgm_route_bind_private(71, 1)) return false;
    for (int i = 0; i < 8; ++i) {
        if (cgm_route_available(71, 1) != visibleBefore || cgm_route_available(71, 2) ||
            !NSEqualRects(window.frame, parked) || window.visible != visibleBefore ||
            NSApp.keyWindow != keyBefore || NSApp.mainWindow != mainBefore ||
            NSApp.isActive != activeBefore || ![NSApp.orderedWindows isEqualToArray:orderedBefore]) return false;
    }
    cgm_route_release(71, 1);
    return NSEqualRects(window.frame, parked) && window.visible == visibleBefore;
}

int main(void) {
    @autoreleasepool {
        [NSApplication sharedApplication];
        NSScreen *screen = NSScreen.screens.firstObject;
        if (!screen) return 1;
        NSRect frame = NSMakeRect(NSMinX(screen.frame) + 80, NSMinY(screen.frame) + 80, 560, 420);
        testWindow = [[NSWindow alloc] initWithContentRect:frame
            styleMask:NSWindowStyleMaskTitled | NSWindowStyleMaskResizable
            backing:NSBackingStoreBuffered defer:YES screen:screen];
        testWindow.releasedWhenClosed = NO;
        frame.origin.x = NSMinX(screen.frame) - 100000;
        bool parked = staysParked(testWindow, frame);
        frame.origin.x = NSMinX(screen.frame) - frame.size.width + 1;
        bool sliver = staysParked(testWindow, frame);
        cgm_route_close();
        [testWindow close];
        return parked && sliver ? 0 : 1;
    }
}
