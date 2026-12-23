// Built only in the disposable test workspace. Exercise the real Blood path
// while failing one actual OS boundary in an otherwise independent process.
#define cgm_vault_write real_write
#define cgm_vault_mkdir real_mkdir
#define cgm_vault_file real_file
#define cgm_vault_sync real_sync
#define cgm_vault_rename real_rename
#define cgm_vault_unlink real_unlink
#include "posix.c"
#undef cgm_vault_write
#undef cgm_vault_mkdir
#undef cgm_vault_file
#undef cgm_vault_sync
#undef cgm_vault_rename
#undef cgm_vault_unlink

static int renamed;
static int removed_asset;

static int fault(const char *name) {
    const char *value = getenv("VAULT_FAULT");
    return value && !strcmp(value, name);
}

static void barrier(void) {
    char go;
    if (write(STDOUT_FILENO, "R", 1) != 1 || read(STDIN_FILENO, &go, 1) != 1) _exit(83);
}

int cgm_vault_mkdir(int parent, const uint8_t *name, size_t len) {
    if (fault("setup") && len == 6 && !memcmp(name, "assets", len)) return -1;
    return real_mkdir(parent, name, len);
}

int cgm_vault_file(int parent, const uint8_t *name, size_t len, int create, int allow_read) {
    if (create && ((fault("sidecar") && len == 15 && !memcmp(name, "campaign.db-wal", len)) ||
                   (fault("asset") && len == 64))) return -1;
    return real_file(parent, name, len, create, allow_read);
}

int cgm_vault_write(int fd, const uint8_t *bytes, size_t len) {
    if (fault("write")) {
        if (len) (void)real_write(fd, bytes, 1);
        errno = ENOSPC;
        return -1;
    }
    return real_write(fd, bytes, len);
}

int cgm_vault_unlink(int parent, const uint8_t *name, size_t len, int directory) {
    int result = real_unlink(parent, name, len, directory);
    if (!result && !directory && len == 64) removed_asset = 1;
    return result;
}

int cgm_vault_sync(int fd) {
    struct stat st;
    if (fstat(fd, &st) < 0) return -1;
    if (fault("collect-sync") && removed_asset && S_ISDIR(st.st_mode)) {
        removed_asset = 0;
        errno = EIO;
        return -1;
    }
    static int paused;
    if (fault("mutate") && !paused && S_ISDIR(st.st_mode)) {
        paused = 1;
        barrier();
    }
    if ((fault("file") && S_ISREG(st.st_mode)) ||
        (fault("directory") && renamed && S_ISDIR(st.st_mode))) return -1;
    return real_sync(fd);
}

int cgm_vault_rename(int dir, const uint8_t *from, size_t flen, const uint8_t *to, size_t tlen) {
    if (fault("race")) barrier();
    if (fault("install")) return -1;
    if (fault("before")) _exit(81);
    int result = real_rename(dir, from, flen, to, tlen);
    if (!result) {
        renamed = 1;
        if (fault("after")) _exit(82);
    }
    return result;
}
