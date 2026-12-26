#import <AppKit/AppKit.h>
#import <CoreGraphics/CoreGraphics.h>
#include <bsm/audit.h>
#include <fcntl.h>
#include <limits.h>
#include <stdatomic.h>
#include <sys/file.h>
#include <sys/stat.h>
#include <unistd.h>

// Rune retains the actual NSWindow for the surrounding autorelease pool.
// Pure routing tests do not link Rune and must never resolve an app window.
__attribute__((weak, noinline)) void *blood_mac_nswindow(uint64_t handle) {
    (void)handle;
    return NULL;
}

typedef struct {
    uint32_t id;
    int32_t x, y, width, height, scale, flags, rotation, pixelWidth, pixelHeight;
    uint32_t uuid[4], session;
    int32_t role;
} Screen;
_Static_assert(sizeof(Screen) == 64, "routing.Screen");

@interface CGMHost : NSObject
@property(weak) NSWindow *window;
@property uint64_t generation;
@property(copy) NSString *destination;
@property BOOL player, moving, resizing, switching;
@end
@implementation CGMHost
@end

static _Atomic uint64_t epoch;
static _Atomic bool changing;
static bool observing, asleep, locked, sessionLost;
static uint64_t validated;
static NSMutableDictionary<NSNumber *, CGMHost *> *hosts;
static NSMutableSet<NSString *> *privateScreens;
static NSMutableDictionary<NSString *, NSNumber *> *claims;
static NSString *audience, *setupScreen;
static uint64_t askedAt;
static NSMutableDictionary<NSNumber *, NSString *> *observedIDs;
static NSMutableSet<NSNumber *> *removedIDs;
static id inputFilter;
static NSMutableArray *workspaceTokens, *windowTokens;
static uint32_t boundSession;

// Launcher and GM processes may share a private screen. No peer can take
// that screen for a player, or open over an existing audience cover. Locks
// carry no text or authority and close automatically on process exit.
static bool claim(NSString *key, bool player) {
    if (!key || claims[key]) return false;
    char directory[PATH_MAX];
    size_t count = confstr(_CS_DARWIN_USER_TEMP_DIR, directory, sizeof(directory));
    if (!count || count > sizeof(directory)) return false;
    int dir = open(directory, O_RDONLY | O_DIRECTORY | O_CLOEXEC | O_NOFOLLOW);
    if (dir < 0) return false;
    NSString *leaf = [NSString stringWithFormat:@"app.campaign-gm.screen-%@.lock", key];
    int fd = openat(dir, leaf.fileSystemRepresentation, O_RDWR | O_CREAT | O_CLOEXEC | O_NONBLOCK | O_NOFOLLOW, 0600);
    close(dir);
    struct stat st;
    if (fd < 0) return false;
    if (fstat(fd, &st) || !S_ISREG(st.st_mode) || st.st_uid != geteuid() || st.st_nlink != 1 ||
        (st.st_mode & 0777) != 0600 || flock(fd, LOCK_NB | (player ? LOCK_EX : LOCK_SH))) {
        close(fd);
        return false;
    }
    claims[key] = @(fd);
    return true;
}

static void unclaim(NSString *key) {
    NSNumber *fd = claims[key];
    if (!fd) return;
    close(fd.intValue);
    [claims removeObjectForKey:key];
}

static NSWindow *windowFor(uint64_t handle) {
    if (!handle || !NSThread.isMainThread) return nil;
    return (__bridge NSWindow *)blood_mac_nswindow(handle);
}

static CGDirectDisplayID screenID(NSScreen *screen) {
    return [screen.deviceDescription[@"NSScreenNumber"] unsignedIntValue];
}

static NSString *identity(NSScreen *screen) {
    CGDirectDisplayID display = screenID(screen);
    if (!display) return nil;
    CFUUIDRef uuid = CGDisplayCreateUUIDFromDisplayID(display);
    if (!uuid) return nil;
    NSString *name = CFBridgingRelease(CFUUIDCreateString(NULL, uuid));
    CFRelease(uuid);
    return name;
}

static bool current(uint64_t revision) {
    return NSThread.isMainThread && observing && !asleep && !locked && !sessionLost &&
        !atomic_load(&changing) && revision && revision == atomic_load(&epoch);
}

// Public output stays opaque black. A hidden private content view also
// withdraws the view's accessibility subtree and blocks new input.
static void conceal(CGMHost *host) {
    NSWindow *w = host.window;
    w.contentView.hidden = YES;
    if (!host.player) {
        w.ignoresMouseEvents = YES;
        w.alphaValue = 0;
    }
}

void cgm_route_hide(void) {
    if (!NSThread.isMainThread) return;
    for (CGMHost *host in hosts.allValues) conceal(host);
}

static void invalidate(void) {
    uint64_t token = atomic_fetch_add(&epoch, 1) + 1;
    if (NSThread.isMainThread && observing) cgm_route_hide();
    dispatch_async(dispatch_get_main_queue(), ^{
        if (!observing || token <= validated) return;
        cgm_route_hide();
        [NSApp postEvent:[NSEvent otherEventWithType:NSEventTypeApplicationDefined
             location:NSZeroPoint modifierFlags:0 timestamp:0 windowNumber:0
             context:nil subtype:0 data1:0 data2:0] atStart:YES];
    });
}

static void changed(CGDirectDisplayID display, CGDisplayChangeSummaryFlags flags, void *context) {
    (void)context;
    // Core Graphics may call off the UI thread. Remember disconnects even
    // when replug completes before the next full AppKit enumeration.
    if (flags & kCGDisplayRemoveFlag) {
        @autoreleasepool {
            @synchronized (CGMHost.class) { [removedIDs addObject:@(display)]; }
        }
    }
    atomic_store(&changing, (flags & kCGDisplayBeginConfigurationFlag) != 0);
    invalidate();
}

static bool contained(NSWindow *w, NSScreen *s) {
    return s && w.screen == s && NSContainsRect(s.frame, w.frame) &&
        w.backingScaleFactor == s.backingScaleFactor;
}

// A setup hint may only identify the location of a neutral prompt. Record
// it after an isolated GM host is actually shown, never in hidden probes.
static void rememberIsolated(CGMHost *host) {
    if (host.player || !current(validated) || NSScreen.screens.count != 1 ||
        !host.window.visible || host.window.contentView.hidden || !host.window.isKeyWindow ||
        ![privateScreens containsObject:host.destination]) return;
    CFStringRef domain = CFSTR("app.campaign-gm.private-display");
    NSString *prior = CFBridgingRelease(CFPreferencesCopyValue(CFSTR("SetupScreen"), domain,
        kCFPreferencesCurrentUser, kCFPreferencesCurrentHost));
    if (![prior isEqual:host.destination]) {
        CFPreferencesSetValue(CFSTR("SetupScreen"), (__bridge CFStringRef)host.destination, domain,
            kCFPreferencesCurrentUser, kCFPreferencesCurrentHost);
        CFPreferencesSynchronize(domain, kCFPreferencesCurrentUser, kCFPreferencesCurrentHost);
    }
}

static void windowChange(NSNotification *n) {
    for (CGMHost *host in hosts.allValues) {
        NSWindow *w = host.window;
        if (w != n.object) continue;
        if ([n.name isEqual:NSWindowWillMoveNotification]) host.moving = YES;
        if ([n.name isEqual:NSWindowWillStartLiveResizeNotification]) host.resizing = YES;
        if ([n.name isEqual:NSWindowDidEndLiveResizeNotification]) host.resizing = NO;
        if ([n.name isEqual:NSWindowWillEnterFullScreenNotification] ||
            [n.name isEqual:NSWindowWillExitFullScreenNotification]) host.switching = YES;
        if ([n.name isEqual:NSWindowDidEnterFullScreenNotification] ||
            [n.name isEqual:NSWindowDidExitFullScreenNotification]) host.switching = NO;
        // Prevent even transient drag/resize exposure. Recheck after native
        // tracking ends; never infer safety from the old screen or the title.
        bool transition = host.switching || ((host.moving || host.resizing) &&
            privateScreens.count != NSScreen.screens.count);
        if (transition || !current(validated) || !contained(w, w.screen) ||
            ![host.destination isEqual:identity(w.screen)]) conceal(host);
        else if ([n.name isEqual:NSWindowDidBecomeKeyNotification]) rememberIsolated(host);
        return;
    }
}

void cgm_route_close(void);

static bool observe(void) {
    if (observing) return true;
    if (CGDisplayRegisterReconfigurationCallback(changed, NULL) != kCGErrorSuccess) return false;
    hosts = [NSMutableDictionary dictionary];
    observedIDs = [NSMutableDictionary dictionary];
    @synchronized (CGMHost.class) { removedIDs = [NSMutableSet set]; }
    privateScreens = [NSMutableSet set];
    claims = [NSMutableDictionary dictionary];
    workspaceTokens = [NSMutableArray array];
    windowTokens = [NSMutableArray array];
    NSNotificationCenter *nc = NSWorkspace.sharedWorkspace.notificationCenter;
    for (NSString *name in @[NSWorkspaceScreensDidSleepNotification, NSWorkspaceScreensDidWakeNotification,
        NSWorkspaceSessionDidResignActiveNotification, NSWorkspaceSessionDidBecomeActiveNotification,
        NSWorkspaceActiveSpaceDidChangeNotification]) {
        [workspaceTokens addObject:[nc addObserverForName:name object:nil queue:NSOperationQueue.mainQueue
            usingBlock:^(NSNotification *n) {
                if ([n.name isEqual:NSWorkspaceScreensDidSleepNotification]) asleep = true;
                if ([n.name isEqual:NSWorkspaceScreensDidWakeNotification]) asleep = false;
                if ([n.name isEqual:NSWorkspaceSessionDidResignActiveNotification]) locked = true;
                if ([n.name isEqual:NSWorkspaceSessionDidBecomeActiveNotification]) locked = false;
                invalidate();
            }]];
    }
    nc = NSNotificationCenter.defaultCenter;
    // Cancel leaves work concealed. Returning to the app, or Command-R
    // while it remains frontmost, explicitly retries without a cable change.
    [windowTokens addObject:[nc addObserverForName:NSApplicationDidBecomeActiveNotification
        object:NSApp queue:NSOperationQueue.mainQueue usingBlock:^(NSNotification *n) {
            (void)n;
            if (hosts.count && !privateScreens.count) askedAt = 0;
        }]];
    for (NSString *name in @[NSWindowWillMoveNotification, NSWindowDidMoveNotification,
        NSWindowWillStartLiveResizeNotification, NSWindowDidEndLiveResizeNotification,
        NSWindowDidResizeNotification, NSWindowDidChangeScreenNotification,
        NSWindowDidChangeBackingPropertiesNotification, NSWindowWillEnterFullScreenNotification,
        NSWindowDidEnterFullScreenNotification, NSWindowWillExitFullScreenNotification,
        NSWindowDidExitFullScreenNotification, NSWindowDidDeminiaturizeNotification,
        NSWindowDidBecomeKeyNotification, NSWindowDidChangeOcclusionStateNotification]) {
        [windowTokens addObject:[nc addObserverForName:name object:nil queue:NSOperationQueue.mainQueue
            usingBlock:^(NSNotification *n) { windowChange(n); }]];
    }
    inputFilter = [NSEvent addLocalMonitorForEventsMatchingMask:
        NSEventMaskKeyDown | NSEventMaskKeyUp | NSEventMaskScrollWheel |
        NSEventMaskLeftMouseDown | NSEventMaskRightMouseDown | NSEventMaskOtherMouseDown
        handler:^NSEvent *(NSEvent *event) {
            if (askedAt && !privateScreens.count && hosts.count && event.type == NSEventTypeKeyDown &&
                (event.modifierFlags & NSEventModifierFlagCommand) &&
                [event.charactersIgnoringModifiers.lowercaseString isEqualToString:@"r"]) {
                askedAt = 0;
                return nil;
            }
            for (CGMHost *host in hosts.allValues) {
                NSWindow *win = host.window;
                if (!win || win != event.window) continue;
                if (host.player || !current(validated) || win.contentView.hidden ||
                    !contained(win, win.screen) || ![host.destination isEqual:identity(win.screen)]) return nil;
                break;
            }
            return event;
        }];
    observing = true;
    if (!inputFilter) { cgm_route_close(); return false; }
    atomic_fetch_add(&epoch, 1);
    return true;
}

void cgm_route_close(void) {
    if (!NSThread.isMainThread || !observing) return;
    cgm_route_hide();
    observing = false;
    CGDisplayRemoveReconfigurationCallback(changed, NULL);
    for (id token in workspaceTokens) [NSWorkspace.sharedWorkspace.notificationCenter removeObserver:token];
    for (id token in windowTokens) [NSNotificationCenter.defaultCenter removeObserver:token];
    workspaceTokens = windowTokens = nil;
    if (inputFilter) [NSEvent removeMonitor:inputFilter];
    inputFilter = nil;
    observedIDs = nil;
    @synchronized (CGMHost.class) { removedIDs = nil; }
    setupScreen = nil;
    askedAt = 0;
    hosts = nil;
    for (NSString *key in claims.allKeys) unclaim(key);
    claims = nil;
    privateScreens = nil;
    audience = nil;
    validated = boundSession = 0;
    locked = asleep = sessionLost = false;
    atomic_store(&changing, false);
}

static uint32_t session(void) {
    NSDictionary *d = CFBridgingRelease(CGSessionCopyCurrentDictionary());
    NSNumber *user = d[(__bridge NSString *)kCGSessionUserIDKey];
    // The optional console-set number is absent on modern desktops. Bind
    // the inherited login session as well as the active, logged-in console.
    auditinfo_addr_t audit = {};
    if (!user || user.unsignedIntValue != getuid() ||
        ![d[(__bridge NSString *)kCGSessionOnConsoleKey] boolValue] ||
        ![d[(__bridge NSString *)kCGSessionLoginDoneKey] boolValue] ||
        getaudit_addr(&audit, sizeof(audit)) != 0 || audit.ai_asid <= 0) return 0;
    return (uint32_t)audit.ai_asid;
}

static bool contains(const CGDirectDisplayID *ids, uint32_t count, CGDirectDisplayID id) {
    for (uint32_t i = 0; i < count; ++i) if (ids[i] == id) return true;
    return false;
}

uint64_t cgm_route_screens(Screen *out, uint64_t capacity) {
    @autoreleasepool {
        if (!NSThread.isMainThread || !out || capacity != 3 || !observe()) return 0;
        uint64_t revision = atomic_load(&epoch);
        if (!current(revision)) return 0;
        uint32_t sid = session();
        if (!sid) return 0;
        if (boundSession && boundSession != sid) {
            sessionLost = true;
            cgm_route_hide();
            for (NSString *key in privateScreens) unclaim(key);
            [privateScreens removeAllObjects];
            audience = nil;
            return 0;
        }
        NSArray<NSScreen *> *screens = NSScreen.screens;
        CGDirectDisplayID online[4], active[4];
        uint32_t count = 0, awake = 0;
        // The fourth entry is a refusal sentinel. Never truncate to a supported setup.
        if (CGGetOnlineDisplayList(4, online, &count) || CGGetActiveDisplayList(4, active, &awake) ||
            count != screens.count || count != awake || !count || count > capacity ||
            screenID(screens[0]) != CGMainDisplayID()) return 0;
        @synchronized (CGMHost.class) {
            for (NSNumber *number in removedIDs) {
                NSString *lost = observedIDs[number];
                if (lost && [privateScreens containsObject:lost]) {
                    [privateScreens removeObject:lost];
                    unclaim(lost);
                }
            }
            [removedIDs removeAllObjects];
        }
        NSMutableDictionary *identities = [NSMutableDictionary dictionary];
        NSMutableSet *seen = [NSMutableSet set];
        for (uint32_t i = 0; i < count; ++i) {
            NSScreen *screen = screens[i];
            CGDirectDisplayID d = screenID(screen);
            NSString *key = identity(screen);
            if (!d || !key || [seen containsObject:key] || !contains(active, awake, d) ||
                !contains(online, count, d)) return 0;
            identities[@(d)] = key;
            [seen addObject:key];
            NSRect f = screen.frame;
            CGRect cg = CGRectMake(f.origin.x, NSMaxY(screens[0].frame) - NSMaxY(f), f.size.width, f.size.height);
            double degrees = CGDisplayRotation(d);
            if (!CGRectEqualToRect(CGDisplayBounds(d), cg) || !NSEqualRects(f, NSIntegralRect(f)) ||
                fabs(f.origin.x) > INT32_MAX || fabs(f.origin.y) > INT32_MAX ||
                f.size.width < 32 || f.size.height < 32 || f.size.width > 16384 || f.size.height > 16384 ||
                (screen.backingScaleFactor != 1 && screen.backingScaleFactor != 2) ||
                (degrees != 0 && degrees != 90 && degrees != 180 && degrees != 270)) return 0;
            bool mirror = CGDisplayIsInMirrorSet(d) || CGDisplayIsInHWMirrorSet(d) ||
                CGDisplayIsAlwaysInMirrorSet(d) || CGDisplayMirrorsDisplay(d) || CGDisplayPrimaryDisplay(d) != d;
            if (mirror || !CGDisplayIsActive(d) || !CGDisplayIsOnline(d) || CGDisplayIsAsleep(d)) return 0;
            NSRect backing = [screen convertRectToBacking:f];
            out[i] = (Screen){ d, f.origin.x, f.origin.y, f.size.width, f.size.height, screen.backingScaleFactor,
                2 | (CGDisplayIsMain(d) ? 1 : 0) | (CGDisplayIsBuiltin(d) ? 16 : 0), degrees,
                backing.size.width, backing.size.height, {0}, sid, [privateScreens containsObject:key] ? 1 :
                    ([audience isEqual:key] && revision == validated ? 2 : 0) };
            [[[NSUUID alloc] initWithUUIDString:key] getUUIDBytes:(unsigned char *)out[i].uuid];
            for (size_t j = 0; j < 4; ++j) out[i].uuid[j] = CFSwapInt32BigToHost(out[i].uuid[j]);
        }
        if (!current(revision)) return 0;
        observedIDs = identities;
        for (NSString *key in privateScreens) if (![seen containsObject:key]) unclaim(key);
        [privateScreens intersectSet:seen];
        if (privateScreens.count && ![privateScreens containsObject:setupScreen]) setupScreen = privateScreens.anyObject;
        if (revision != validated) audience = nil;
        boundSession = sid;
        return revision;
    }
}

static NSScreen *screenFor(CGDirectDisplayID display) {
    for (NSScreen *s in NSScreen.screens) if (screenID(s) == display) return s;
    return nil;
}

static bool place(NSWindow *win, NSScreen *screen, NSRect frame) {
    if (!screen || win.styleMask & NSWindowStyleMaskFullScreen) return false;
    NSRect area = screen.visibleFrame;
    if (!NSContainsRect(screen.frame, area)) return false;
    if (frame.size.width <= 0 || frame.size.height <= 0) {
        frame = win.frame;
        frame.origin.x = floor(NSMidX(area) - frame.size.width / 2);
        frame.origin.y = floor(NSMidY(area) - frame.size.height / 2);
    }
    frame.size.width = MIN(MAX(frame.size.width, win.minSize.width), area.size.width);
    frame.size.height = MIN(MAX(frame.size.height, win.minSize.height), area.size.height);
    frame.origin.x = MAX(NSMinX(area), MIN(frame.origin.x, NSMaxX(area) - frame.size.width));
    frame.origin.y = MAX(NSMinY(area), MIN(frame.origin.y, NSMaxY(area) - frame.size.height));
    [win setFrame:frame display:NO];
    return contained(win, screen) && NSContainsRect(area, win.frame);
}

// A remembered hardware identity locates a neutral confirmation only. Never
// infer a private role from the main screen, a window title, or a rectangle.
int32_t cgm_route_setup(uint64_t revision, uint64_t handle) {
    @autoreleasepool {
        if (!current(revision) || privateScreens.count) return 0;
        NSWindow *win = windowFor(handle);
        bool recovery = hosts.count != 0;
        if (!win || (!recovery && win.visible)) return 0;
        if (recovery && (askedAt == revision || hosts[@(handle)].window != win ||
            hosts[@(handle)].player || !win.contentView.hidden)) return 0;
        NSArray<NSScreen *> *screens = NSScreen.screens;
        NSScreen *candidate = nil;
        if (!recovery && screens.count == 1) candidate = screens[0];
        else {
            NSString *preferred = recovery ? setupScreen : CFBridgingRelease(CFPreferencesCopyValue(
                CFSTR("SetupScreen"), CFSTR("app.campaign-gm.private-display"),
                kCFPreferencesCurrentUser, kCFPreferencesCurrentHost));
            for (NSScreen *s in screens) if ([identity(s) isEqual:preferred]) candidate = s;
        }
        NSString *key = identity(candidate);
        if (!key || !claim(key, false)) return 0;
        // An isolated, built-in panel is the bootstrap surface. External
        // screens and cold multimonitor starts always need explicit setup.
        if (recovery || screens.count != 1 || !CGDisplayIsBuiltin(screenID(candidate))) {
            NSAlert *alert = [[NSAlert alloc] init];
            alert.messageText = @"Use this display for private GM work?";
            alert.informativeText = recovery
                ? @"Confirm only if nobody at the table can see this screen. To retry after Cancel, switch back to the app or press Command-R."
                : @"Confirm only if nobody at the table can see this screen.";
            [alert addButtonWithTitle:@"Cancel"];
            [alert addButtonWithTitle:@"Use private display"];
            alert.window.movable = NO;
            if (!place(alert.window, candidate, NSZeroRect) ||
                [alert runModal] != NSAlertSecondButtonReturn || !contained(alert.window, candidate)) {
                if (recovery) askedAt = revision;
                unclaim(key);
                return 0;
            }
        }
        if (!current(revision) || ![key isEqual:identity(candidate)]) {
            unclaim(key);
            return 0;
        }
        askedAt = 0;
        setupScreen = key;
        [privateScreens addObject:key];
        return 1;
    }
}

int32_t cgm_route_bind(uint64_t revision, uint64_t handle, uint64_t generation, uint32_t display,
                       int32_t player, int32_t x, int32_t y, int32_t width, int32_t height) {
    @autoreleasepool {
        if (!current(revision) || !generation || hosts[@(handle)]) return 0;
        NSWindow *win = windowFor(handle);
        NSScreen *screen = screenFor(display);
        NSString *key = identity(screen);
        if (!key || !win || !win.contentView || win.visible) return 0;
        for (CGMHost *other in hosts.allValues) if (other.window == win || other.player) return 0;
        win.tabbingMode = NSWindowTabbingModeDisallowed;
        win.restorable = NO;
        if (player) {
            if (hosts.count || privateScreens.count || CGDisplayIsBuiltin(display)) return 0;
            win.movable = NO;
            win.opaque = YES;
            win.backgroundColor = NSColor.blackColor;
            if (!contained(win, screen) || !NSEqualRects(screen.frame, win.frame)) return 0;
        } else {
            if (![privateScreens containsObject:key]) return 0;
            win.contentView.hidden = YES;
            win.alphaValue = 0;
            win.collectionBehavior = NSWindowCollectionBehaviorFullScreenPrimary;
            if (!place(win, screen, NSMakeRect(x, y, width, height))) return 0;
        }
        if (!current(revision)) return 0;
        if (player && !claim(key, true)) return 0;
        CGMHost *host = [[CGMHost alloc] init];
        host.window = win;
        host.generation = generation;
        host.destination = key;
        host.player = player != 0;
        hosts[@(handle)] = host;
        return 1;
    }
}

// The local layout is read only after the owner supplies campaign identity.
// Apply its private placement while covered, then require a new full guard.
int32_t cgm_route_restore(uint64_t revision, uint64_t handle, uint64_t generation, uint32_t display,
                          int32_t x, int32_t y, int32_t width, int32_t height) {
    @autoreleasepool {
        if (!current(revision) || revision != validated) return 0;
        CGMHost *host = hosts[@(handle)];
        NSWindow *win = host.window;
        NSScreen *screen = screenFor(display);
        if (!win || host.player || host.generation != generation || win != windowFor(handle) ||
            !screen || ![privateScreens containsObject:identity(screen)] ||
            host.moving || host.resizing || host.switching || win.miniaturized) return 0;
        conceal(host);
        return place(win, screen, NSMakeRect(x, y, width, height)) && current(revision);
    }
}

int32_t cgm_route_assign(uint64_t revision, uint32_t display, int32_t role) {
    @autoreleasepool {
        if (!current(revision) || revision != validated || !hosts.count || role < 0 || role > 2) return 0;
        NSString *key = identity(screenFor(display));
        if (!key) return 0;
        for (CGMHost *host in hosts.allValues) {
            if (host.player || [host.destination isEqual:key] ||
                [identity(host.window.screen) isEqual:key]) return 0;
        }
        if (role == 2 && (CGDisplayIsBuiltin(display) || audience)) return 0;
        if (role == 1 && privateScreens.count >= 2) return 0;
        if (role != 0 && ([privateScreens containsObject:key] || [audience isEqual:key])) return 0;
        if (role == 2) {
            // Check now for useful feedback. The player independently
            // acquires an exclusive claim before it can reveal black.
            if (!claim(key, true)) return 0;
            unclaim(key);
            audience = key;
        } else if (role == 1) {
            if (!claim(key, false)) return 0;
            [privateScreens addObject:key];
        } else {
            if ([privateScreens containsObject:key]) {
                if (privateScreens.count < 2) return 0;
                [privateScreens removeObject:key];
                unclaim(key);
                if ([setupScreen isEqual:key]) setupScreen = privateScreens.anyObject;
            }
            if ([audience isEqual:key]) audience = nil;
        }
        // Do not consume a simultaneous native invalidation as if it had
        // validated this role. Roll back new grants and leave removals safe.
        uint64_t expected = revision;
        if (!current(revision) || !atomic_compare_exchange_strong(&epoch, &expected, revision + 1)) {
            if (role == 2) audience = nil;
            if (role == 1) { [privateScreens removeObject:key]; unclaim(key); }
            return 0;
        }
        validated = revision + 1;
        return 1;
    }
}

static NSScreen *survivor(NSString *preferred) {
    NSScreen *fallback = nil;
    for (NSScreen *s in NSScreen.screens) {
        NSString *key = identity(s);
        if (![privateScreens containsObject:key]) continue;
        if ([key isEqual:preferred]) return s;
        if (!fallback) fallback = s;
    }
    return fallback;
}

static bool checkPlayer(NSWindow *win, CGMHost *host, uint32_t display, int32_t visible) {
    NSScreen *s = win.screen;
    if (!host.player || !contained(win, s) || display != screenID(s) ||
        ![host.destination isEqual:identity(s)] || win.movable || !win.ignoresMouseEvents ||
        win.canBecomeKeyWindow || win.canBecomeMainWindow || !win.opaque || win.hasShadow ||
        win.level != NSScreenSaverWindowLevel || win.alphaValue != 1 ||
        !NSEqualRects(s.frame, win.frame) || win.contentView.hidden) return false;
    return !visible || (win.visible && !win.miniaturized);
}

int32_t cgm_route_window(uint64_t revision, uint32_t display, int32_t visible) {
    @autoreleasepool {
        if (!current(revision) || !hosts.count) return 0;
        bool shown = false;
        for (NSNumber *handle in hosts) {
            CGMHost *host = hosts[handle];
            NSWindow *w = host.window;
            if (!w || !w.contentView || w != windowFor(handle.unsignedLongLongValue)) return 0;
            if (display) {
                if (hosts.count != 1 || !checkPlayer(w, host, display, visible)) return 0;
                continue;
            }
            if (host.player || !privateScreens.count) return 0;
            if (!NSEvent.pressedMouseButtons) host.moving = NO;
            if (host.switching || ((host.moving || host.resizing) && privateScreens.count != NSScreen.screens.count)) {
                conceal(host);
                continue;
            }
            NSScreen *s = w.screen;
            if (!contained(w, s) || ![privateScreens containsObject:identity(s)]) {
                conceal(host);
                if (host.moving || host.resizing) continue;
                if (visible || !place(w, survivor(host.destination), NSZeroRect)) return 0;
                s = w.screen;
            }
            if (!current(revision) || !contained(w, s) || ![privateScreens containsObject:identity(s)]) return 0;
            host.destination = identity(s);
            if (!visible) {
                w.contentView.hidden = NO;
                w.ignoresMouseEvents = NO;
                w.alphaValue = 1;
            }
            if (w.visible && !w.miniaturized && !w.contentView.hidden && w.alphaValue == 1) shown = true;
        }
        if (!current(revision) || (!display && visible == 1 && !shown)) {
            cgm_route_hide();
            return 0;
        }
        validated = revision;
        return 1;
    }
}

uint64_t cgm_route_name(uint64_t revision, uint32_t display, uint8_t *out, uint64_t capacity) {
    @autoreleasepool {
        if (!current(revision) || !out) return 0;
        NSData *data = [screenFor(display).localizedName dataUsingEncoding:NSUTF8StringEncoding];
        if (!data.length || data.length > capacity) return 0;
        memcpy(out, data.bytes, data.length);
        return data.length;
    }
}

uint32_t cgm_route_location(uint64_t handle, uint64_t generation, int32_t *out, uint64_t count) {
    @autoreleasepool {
        if (!current(validated) || count != 4 || !out) return 0;
        CGMHost *host = hosts[@(handle)];
        NSWindow *w = host.window;
        if (!w || host.player || host.generation != generation || w != windowFor(handle) ||
            !contained(w, w.screen) || ![privateScreens containsObject:identity(w.screen)] ||
            w.contentView.hidden || host.moving || host.switching || host.resizing ||
            w.miniaturized || (w.styleMask & NSWindowStyleMaskFullScreen)) return 0;
        NSRect f = w.frame;
        out[0] = f.origin.x;
        out[1] = f.origin.y;
        out[2] = f.size.width;
        out[3] = f.size.height;
        return screenID(w.screen);
    }
}

void cgm_route_release(uint64_t handle, uint64_t generation) {
    @autoreleasepool {
        if (!NSThread.isMainThread) return;
        CGMHost *host = hosts[@(handle)];
        if (!host || host.generation != generation) return;
        conceal(host);
        if (host.player) unclaim(host.destination);
        [hosts removeObjectForKey:@(handle)];
    }
}

uint32_t cgm_route_preferences(void) {
    @autoreleasepool {
        if (!NSThread.isMainThread) return 0;
        NSWorkspace *w = NSWorkspace.sharedWorkspace;
        CGFloat body = [NSFont preferredFontForTextStyle:NSFontTextStyleBody options:@{}].pointSize;
        uint32_t scale = (uint32_t)round(100 * MAX(1, body / NSFont.systemFontSize));
        return (scale << 8) | (w.accessibilityDisplayShouldIncreaseContrast ? 1 : 0) |
            (w.accessibilityDisplayShouldReduceMotion ? 2 : 0) |
            (w.accessibilityDisplayShouldDifferentiateWithoutColor ? 4 : 0);
    }
}

int32_t cgm_route_session_lost(void) {
    return NSThread.isMainThread && sessionLost;
}

// Validate the specific origin, not just the existence of another safe
// private window. A hidden or minimized peer may not initiate new work.
static NSWindow *verifiedPrivate(uint64_t handle, uint64_t generation) {
    if (!current(validated)) return nil;
    CGMHost *host = hosts[@(handle)];
    NSWindow *w = host.window;
    if (!host || host.player || host.generation != generation || !w ||
        w != windowFor(handle) || !w.visible || w.miniaturized || w.contentView.hidden ||
        w.ignoresMouseEvents || w.alphaValue != 1 || !contained(w, w.screen) ||
        ![host.destination isEqual:identity(w.screen)] || ![privateScreens containsObject:host.destination]) return nil;
    return w;
}

int32_t cgm_route_available(uint64_t handle, uint64_t generation) {
    return verifiedPrivate(handle, generation) != nil;
}

// Accessibility actions additionally require the current key window.
NSWindow *cgm_route_private_window(uint64_t handle, uint64_t generation) {
    NSWindow *w = verifiedPrivate(handle, generation);
    return w.isKeyWindow ? w : nil;
}
