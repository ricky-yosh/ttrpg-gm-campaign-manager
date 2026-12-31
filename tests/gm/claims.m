#import "../../pkg/routing/route.m"
#import <spawn.h>
#import <sys/wait.h>

extern char **environ;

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
