#import "../../pkg/routing/route.m"
#import <spawn.h>
#import <sys/wait.h>

extern char **environ;
extern void cgm_test_set_route_window(NSWindow *window);

static bool parkedWindowGuard() {
    [NSApplication sharedApplication];
    NSScreen *destination = NSScreen.screens.firstObject;
    if (!destination) { fprintf(stderr, "no synthetic test display is available\n"); return false; }
    NSRect initial = NSMakeRect(NSMinX(destination.frame) + 80, NSMinY(destination.frame) + 80, 560, 420);
    NSWindow *window = [[NSWindow alloc] initWithContentRect:initial
        styleMask:NSWindowStyleMaskTitled backing:NSBackingStoreBuffered defer:YES screen:destination];
    if (!window) { fprintf(stderr, "could not create synthetic window\n"); return false; }
    window.releasedWhenClosed = NO;
    window.contentView = [[NSView alloc] initWithFrame:NSMakeRect(0, 0, initial.size.width, initial.size.height)];
    NSString *key = identity(destination);
    if (!key) { fprintf(stderr, "synthetic test display has no identity\n"); return false; }
    hosts = [NSMutableDictionary dictionary];
    privateScreens = [NSMutableSet setWithObject:key];
    claims = [NSMutableDictionary dictionary];
    observing = true;
    asleep = false;
    locked = false;
    sessionLost = false;
    atomic_store(&changing, false);
    atomic_store(&epoch, 71);
    validated = 71;
    CGMHost *host = [[CGMHost alloc] init];
    host.window = window;
    host.generation = 1;
    host.destination = key;
    hosts[@71] = host;
    cgm_test_set_route_window(window);
    NSRect parked = NSMakeRect(NSMinX(destination.frame) - 100000, NSMinY(destination.frame) + 80,
                               initial.size.width, initial.size.height);
    [window setFrame:parked display:NO];
    NSWindow *keyBefore = NSApp.keyWindow;
    NSWindow *mainBefore = NSApp.mainWindow;
    NSArray<NSWindow *> *orderedBefore = NSApp.orderedWindows;
    BOOL activeBefore = NSApp.isActive;
    BOOL visibleBefore = window.isVisible;
    NSRect frameBefore = window.frame;
    if (!NSEqualRects(frameBefore, parked)) {
        fprintf(stderr, "AppKit changed synthetic parked frame from %.0f,%.0f,%.0f,%.0f to %.0f,%.0f,%.0f,%.0f\n",
                parked.origin.x, parked.origin.y, parked.size.width, parked.size.height,
                frameBefore.origin.x, frameBefore.origin.y, frameBefore.size.width, frameBefore.size.height);
        return false;
    }
    for (int i = 0; i < 8; ++i) {
        int32_t checked = cgm_route_window(71, 0, 0);
        if (checked != 1 || !NSEqualRects(window.frame, frameBefore) ||
            window.isVisible != visibleBefore || window.isKeyWindow || window.isMainWindow ||
            NSApp.keyWindow != keyBefore || NSApp.mainWindow != mainBefore || NSApp.isActive != activeBefore ||
            ![NSApp.orderedWindows isEqualToArray:orderedBefore]) {
            fprintf(stderr, "parked guard iteration %d failed with status %d\n", i, checked);
            return false;
        }
    }
    cgm_test_set_route_window(nil);
    [window close];
    return true;
}

static int peer(const char *path, NSString *key, bool player) {
    char *args[] = {(char *)path, player ? "player" : "gm", (char *)key.UTF8String, NULL};
    pid_t child;
    int status;
    if (posix_spawn(&child, path, NULL, NULL, args, environ) || waitpid(child, &status, 0) != child ||
        !WIFEXITED(status)) return -1;
    return WEXITSTATUS(status);
}

int main(int argc, char **argv) {
    @autoreleasepool {
        claims = [NSMutableDictionary dictionary];
        if (argc == 3) {
            NSString *key = [NSString stringWithUTF8String:argv[2]];
            if (![key hasPrefix:@"synthetic-"] || ![[NSUUID alloc] initWithUUIDString:[key substringFromIndex:10]]) return 2;
            return claim(key, !strcmp(argv[1], "player")) ? 0 : 1;
        }
        if (argc != 1) return 2;
        NSRect privateScreen = NSMakeRect(0, 0, 1920, 1080);
        NSRect playerScreen = NSMakeRect(1920, 0, 1280, 720);
        NSRect parked = NSMakeRect(-604, 120, 600, 680);
        NSRect sliver = NSMakeRect(-599, 120, 600, 680);
        NSRect unsafe = NSMakeRect(1319, 120, 602, 680);
        NSRect contained = NSMakeRect(1400, 120, 500, 680);
        if (!parkedOffscreenGeometry(parked, privateScreen, true, NSIntersectsRect(parked, playerScreen)) ||
            !parkedOffscreenGeometry(sliver, privateScreen, true, NSIntersectsRect(sliver, playerScreen)) ||
            parkedOffscreenGeometry(parked, privateScreen, false, NSIntersectsRect(parked, playerScreen)) ||
            parkedOffscreenGeometry(unsafe, privateScreen, true, NSIntersectsRect(unsafe, playerScreen)) ||
            parkedOffscreenGeometry(contained, privateScreen, true, false)) return 8;
        if (!parkedWindowGuard()) return 9;
        NSString *key = [@"synthetic-" stringByAppendingString:NSUUID.UUID.UUIDString];
        if (!claim(key, false) || peer(argv[0], key, false) != 0 || peer(argv[0], key, true) != 1) return 3;
        unclaim(key);
        if (!claim(key, true) || peer(argv[0], key, false) != 1 || peer(argv[0], key, true) != 1) return 4;
        unclaim(key);
        if (peer(argv[0], key, true) != 0 || peer(argv[0], key, false) != 0) return 5;
        char directory[PATH_MAX];
        size_t count = confstr(_CS_DARWIN_USER_TEMP_DIR, directory, sizeof(directory));
        if (!count || count > sizeof(directory)) return 6;
        NSString *leaf = [NSString stringWithFormat:@"app.campaign-gm.screen-%@.lock", key];
        int dir = open(directory, O_RDONLY | O_DIRECTORY | O_CLOEXEC | O_NOFOLLOW);
        if (dir < 0 || unlinkat(dir, leaf.fileSystemRepresentation, 0)) return 7;
        close(dir);
        puts("Two private peers shared a display. Player conflicts refused. Process exit released both claim types.");
    }
    return 0;
}
