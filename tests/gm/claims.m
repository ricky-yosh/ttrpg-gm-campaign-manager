// Standalone Mac probe. Use the production claim functions directly without
// exporting a test operation to either app or enumerating real displays.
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
            // Exit with the lock still held, as on loss of its owning child.
            NSString *key = [NSString stringWithUTF8String:argv[2]];
            if (![key hasPrefix:@"synthetic-"] || ![[NSUUID alloc] initWithUUIDString:[key substringFromIndex:10]]) return 2;
            return claim(key, !strcmp(argv[1], "player")) ? 0 : 1;
        }
        if (argc != 1) return 2;
        NSString *key = [@"synthetic-" stringByAppendingString:NSUUID.UUID.UUIDString];
        if (!claim(key, false) || peer(argv[0], key, false) != 0 || peer(argv[0], key, true) != 1) return 3;
        unclaim(key);
        if (!claim(key, true) || peer(argv[0], key, false) != 1 || peer(argv[0], key, true) != 1) return 4;
        unclaim(key);
        if (peer(argv[0], key, true) != 0 || peer(argv[0], key, false) != 0) return 5;
        // Only this probe knows the disposable UUID. Production never unlinks
        // a lock path, because a peer could already hold its inode.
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
