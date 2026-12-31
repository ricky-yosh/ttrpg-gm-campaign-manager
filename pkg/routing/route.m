#import <AppKit/AppKit.h>

__attribute__((weak, noinline)) void *blood_mac_nswindow(uint64_t handle) {
    (void)handle;
    return NULL;
}

@interface CGMPrivateWindow : NSObject
@property(weak) NSWindow *window;
@property uint64_t generation;
@end
@implementation CGMPrivateWindow
@end

static NSMutableDictionary<NSNumber *, CGMPrivateWindow *> *privateWindows;

static NSWindow *windowFor(uint64_t handle) {
    if (!handle || !NSThread.isMainThread) return nil;
    return (__bridge NSWindow *)blood_mac_nswindow(handle);
}

static NSMutableDictionary<NSNumber *, CGMPrivateWindow *> *registry(void) {
    if (!privateWindows) privateWindows = [NSMutableDictionary dictionary];
    return privateWindows;
}

static NSWindow *availableWindow(uint64_t handle, uint64_t generation) {
    if (!NSThread.isMainThread || !handle || !generation) return nil;
    CGMPrivateWindow *entry = privateWindows[@(handle)];
    NSWindow *window = entry.window;
    if (!entry || entry.generation != generation || !window || window != windowFor(handle) || !window.contentView) return nil;
    if (!window.visible || window.miniaturized || window.contentView.hidden ||
        window.ignoresMouseEvents || window.alphaValue != 1) return nil;
    return window;
}

void cgm_route_hide(void) {
    if (!NSThread.isMainThread) return;
    for (CGMPrivateWindow *entry in privateWindows.allValues) {
        NSWindow *window = entry.window;
        if (!window) continue;
        window.contentView.hidden = YES;
        window.ignoresMouseEvents = YES;
        window.alphaValue = 0;
    }
}

int32_t cgm_route_bind_private(uint64_t handle, uint64_t generation) {
    @autoreleasepool {
        if (!NSThread.isMainThread || !handle || !generation) return 0;
        NSWindow *window = windowFor(handle);
        if (!window || !window.contentView) return 0;
        NSMutableDictionary<NSNumber *, CGMPrivateWindow *> *entries = registry();
        CGMPrivateWindow *existing = entries[@(handle)];
        if (existing && existing.generation == generation && existing.window == window) return 1;
        CGMPrivateWindow *entry = [[CGMPrivateWindow alloc] init];
        entry.window = window;
        entry.generation = generation;
        entries[@(handle)] = entry;
        window.tabbingMode = NSWindowTabbingModeDisallowed;
        window.restorable = NO;
        return 1;
    }
}

void cgm_route_release(uint64_t handle, uint64_t generation) {
    @autoreleasepool {
        if (!NSThread.isMainThread) return;
        CGMPrivateWindow *entry = privateWindows[@(handle)];
        if (!entry || entry.generation != generation) return;
        [privateWindows removeObjectForKey:@(handle)];
    }
}

uint32_t cgm_route_preferences(void) {
    @autoreleasepool {
        if (!NSThread.isMainThread) return 0;
        NSWorkspace *workspace = NSWorkspace.sharedWorkspace;
        CGFloat body = [NSFont preferredFontForTextStyle:NSFontTextStyleBody options:@{}].pointSize;
        uint32_t scale = (uint32_t)round(100 * MAX(1, body / NSFont.systemFontSize));
        return (scale << 8) | (workspace.accessibilityDisplayShouldIncreaseContrast ? 1 : 0) |
            (workspace.accessibilityDisplayShouldReduceMotion ? 2 : 0) |
            (workspace.accessibilityDisplayShouldDifferentiateWithoutColor ? 4 : 0);
    }
}

int32_t cgm_route_available(uint64_t handle, uint64_t generation) {
    @autoreleasepool {
        return availableWindow(handle, generation) != nil;
    }
}

NSWindow *cgm_route_private_window(uint64_t handle, uint64_t generation) {
    NSWindow *window = availableWindow(handle, generation);
    return window.isKeyWindow ? window : nil;
}

void cgm_route_close(void) {
    if (!NSThread.isMainThread) return;
    cgm_route_hide();
    [privateWindows removeAllObjects];
    privateWindows = nil;
}
