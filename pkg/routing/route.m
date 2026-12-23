#import <AppKit/AppKit.h>
#import <CoreGraphics/CoreGraphics.h>
#include <stdatomic.h>

// Only scalar display facts cross the ABI. Callbacks never retain a Blood
// pointer. All NSWindow access, including concealment, runs on the UI thread.
typedef struct {
    uint32_t id;
    int32_t x, y, width, height, scale, flags;
} Screen;
_Static_assert(sizeof(Screen) == 28, "routing.Screen");

static _Atomic uint64_t epoch;
static _Atomic bool changing;
static bool observing;
static __weak NSWindow *guarded;
static CGDirectDisplayID pinned;
static uint64_t validated;
static id sleepToken, lockToken;

void cgm_route_hide(void) {
    if ([NSThread isMainThread]) guarded.contentView.hidden = YES;
}

static void invalidate(void) {
    uint64_t token = atomic_fetch_add(&epoch, 1) + 1;
    if ([NSThread isMainThread] && observing) cgm_route_hide();
    dispatch_async(dispatch_get_main_queue(), ^{
        if (!observing || token <= validated) return;
        cgm_route_hide();
        [NSApp postEvent:[NSEvent otherEventWithType:NSEventTypeApplicationDefined
             location:NSZeroPoint modifierFlags:0 timestamp:0 windowNumber:0
             context:nil subtype:0 data1:0 data2:0] atStart:YES];
    });
}

static void changed(CGDirectDisplayID display, CGDisplayChangeSummaryFlags flags, void *context) {
    (void)display;
    (void)context;
    atomic_store(&changing, (flags & kCGDisplayBeginConfigurationFlag) != 0);
    invalidate();
}

static bool observe(void) {
    if (observing) return true;
    if (CGDisplayRegisterReconfigurationCallback(changed, NULL) != kCGErrorSuccess) return false;
    NSNotificationCenter *nc = NSWorkspace.sharedWorkspace.notificationCenter;
    sleepToken = [nc addObserverForName:NSWorkspaceScreensDidSleepNotification object:nil
        queue:nil usingBlock:^(NSNotification *n) { (void)n; invalidate(); }];
    lockToken = [nc addObserverForName:NSWorkspaceSessionDidResignActiveNotification object:nil
        queue:nil usingBlock:^(NSNotification *n) { (void)n; invalidate(); }];
    observing = true;
    atomic_fetch_add(&epoch, 1);
    return true;
}

void cgm_route_close(void) {
    if (![NSThread isMainThread] || !observing) return;
    observing = false;
    CGDisplayRemoveReconfigurationCallback(changed, NULL);
    NSNotificationCenter *nc = NSWorkspace.sharedWorkspace.notificationCenter;
    [nc removeObserver:sleepToken];
    [nc removeObserver:lockToken];
    sleepToken = lockToken = nil;
    guarded = nil;
    pinned = 0;
    validated = 0;
}

static CGDirectDisplayID screenID(NSScreen *screen) {
    return [screen.deviceDescription[@"NSScreenNumber"] unsignedIntValue];
}

uint64_t cgm_route_screens(Screen *out, uint64_t capacity) {
    @autoreleasepool {
        if (![NSThread isMainThread] || !out || capacity != 2 || !observe()) return 0;
        uint64_t revision = atomic_load(&epoch);
        if (atomic_load(&changing)) return 0;
        NSArray<NSScreen *> *screens = NSScreen.screens;
        CGDirectDisplayID online[3], active[3];
        uint32_t count = 0, awake = 0;
        if (CGGetOnlineDisplayList(3, online, &count) || CGGetActiveDisplayList(3, active, &awake) ||
            count != screens.count || count != awake || !count || count > capacity ||
            active[0] != CGMainDisplayID()) return 0;
        for (uint32_t i = 0; i < count; ++i) {
            NSScreen *screen = screens[i];
            CGDirectDisplayID d = screenID(screen);
            if (!d || active[i] != d || (online[0] != d && online[count - 1] != d)) return 0;
            NSRect f = screen.frame;
            // Quartz measures down from the upper-left corner of the main screen.
            CGRect cg = CGRectMake(f.origin.x, NSMaxY(screens[0].frame) - NSMaxY(f), f.size.width, f.size.height);
            if (!CGRectEqualToRect(CGDisplayBounds(d), cg) || !NSEqualRects(f, NSIntegralRect(f)) ||
                fabs(f.origin.x) > INT32_MAX || fabs(f.origin.y) > INT32_MAX ||
                fabs(f.size.width) > INT32_MAX || fabs(f.size.height) > INT32_MAX ||
                (screen.backingScaleFactor != 1 && screen.backingScaleFactor != 2)) return 0;
            bool mirror = CGDisplayIsInMirrorSet(d) || CGDisplayIsInHWMirrorSet(d) ||
                CGDisplayIsAlwaysInMirrorSet(d) || CGDisplayMirrorsDisplay(d) || CGDisplayPrimaryDisplay(d) != d;
            out[i] = (Screen){ d, f.origin.x, f.origin.y, f.size.width, f.size.height,
                screen.backingScaleFactor, (CGDisplayIsMain(d) ? 1 : 0) |
                (CGDisplayIsActive(d) && CGDisplayIsOnline(d) ? 2 : 0) |
                (mirror ? 4 : 0) | (CGDisplayIsAsleep(d) ? 8 : 0) |
                (i && CGDisplayIsBuiltin(d) ? 16 : 0) };
        }
        return !atomic_load(&changing) && revision == atomic_load(&epoch) ? revision : 0;
    }
}

static void confineGM(NSWindow *win, bool lock) {
    win.movable = !lock;
    if (lock) win.styleMask &= ~NSWindowStyleMaskResizable;
    else win.styleMask |= NSWindowStyleMaskResizable;
    win.collectionBehavior = NSWindowCollectionBehaviorFullScreenNone;
    NSRect area = NSScreen.screens.firstObject.visibleFrame;
    NSRect f = win.frame;
    f.size.width = MIN(f.size.width, area.size.width);
    f.size.height = MIN(f.size.height, area.size.height);
    f.origin.x = floor(NSMidX(area) - f.size.width / 2);
    f.origin.y = floor(NSMidY(area) - f.size.height / 2);
    [win setFrame:f display:NO];
}

// One window per process. Check the actual window.screen without using the
// UI host's main-screen fallback. Only the initial hidden window may bind.
int32_t cgm_route_window(uint64_t revision, uint32_t display, int32_t kind, int32_t visible) {
    @autoreleasepool {
        if (![NSThread isMainThread] || !observing || revision != atomic_load(&epoch)) return 0;
        bool player = kind == 1;
        bool lock = kind != 0;
        NSString *title = player ? @"Campaign Player" : @"Campaign GM";
        NSWindow *win = nil;
        for (NSWindow *w in NSApp.windows) {
            if (![title isEqualToString:w.title]) continue;
            if (win) return 0;
            win = w;
        }
        if (!win || !win.contentView || (pinned && (guarded != win || pinned != display))) return 0;
        if (!pinned) {
            if (visible || win.visible) return 0;
            guarded = win;
            pinned = display;
            win.tabbingMode = NSWindowTabbingModeDisallowed;
            if (player) {
                win.movable = NO;
                win.opaque = YES;
                win.backgroundColor = NSColor.blackColor;
            } else {
                confineGM(win, lock);
            }
        } else if (!player && !visible && revision != validated) {
            confineGM(win, lock);
        }
        NSScreen *s = win.screen;
        if (!s || screenID(s) != display || (lock && (win.movable || !NSContainsRect(s.frame, win.frame))) ||
            (visible && (!win.visible || win.miniaturized || win.contentView.hidden))) return 0;
        if (player && (!win.ignoresMouseEvents || win.canBecomeKeyWindow || win.canBecomeMainWindow ||
            !win.opaque || win.hasShadow || win.level != NSScreenSaverWindowLevel || win.alphaValue != 1 ||
            !NSEqualRects(s.frame, win.frame) || win.backingScaleFactor != s.backingScaleFactor ||
            win.contentView.hidden)) return 0;
        if (atomic_load(&changing) || revision != atomic_load(&epoch)) return 0;
        validated = revision;
        if (!player && !visible) win.contentView.hidden = NO;
        return 1;
    }
}
