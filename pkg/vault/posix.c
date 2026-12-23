#define _GNU_SOURCE
#define _DARWIN_C_SOURCE
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <sys/stat.h>
#include <unistd.h>

#ifdef __APPLE__
#include <CommonCrypto/CommonDigest.h>
#include <sys/mount.h>
#else
#include <linux/magic.h>
#include <openssl/evp.h>
#include <openssl/sha.h>
#include <sys/syscall.h>
#include <sys/vfs.h>
#endif

void cgm_vault_nonce(uint8_t *out, size_t len) {
#ifdef __APPLE__
    arc4random_buf(out, len);
#else
    if (getentropy(out, len) != 0) abort();
#endif
}

void cgm_vault_digest(const uint8_t *bytes, size_t len, uint8_t *out, size_t capacity) {
    if (capacity != 32) abort();
#ifdef __APPLE__
    CC_SHA256_CTX context;
    CC_SHA256_Init(&context);
    while (len) {
        CC_LONG count = len > UINT_MAX ? UINT_MAX : (CC_LONG)len;
        CC_SHA256_Update(&context, bytes, count);
        len -= count;
        bytes += count;
    }
    CC_SHA256_Final(out, &context);
#else
    if (!SHA256(bytes, len, out)) abort();
#endif
}

// Also used by the IPC election. Derive the physical path from the open handle.
int cgm_vault_path(int fd, uint8_t *out, size_t capacity) {
    char path[PATH_MAX];
#ifdef __APPLE__
    if (fcntl(fd, F_GETPATH, path) < 0) return -1;
    size_t len = strlen(path);
#else
    char link[64];
    snprintf(link, sizeof(link), "/proc/self/fd/%d", fd);
    ssize_t n = readlink(link, path, sizeof(path));
    if (n < 1 || n == sizeof(path)) return -1;
    size_t len = (size_t)n;
#endif
    if (len >= capacity || path[0] != '/') return -1;
    memcpy(out, path, len);
    out[len] = 0;
    return (int)len;
}

static int local_name(const char *part) {
    return strncasecmp(part, "Dropbox", 7) && strncasecmp(part, "OneDrive", 8) &&
           strncasecmp(part, "Google Drive", 12) && strcasecmp(part, "CloudStorage") &&
           strcasecmp(part, "Mobile Documents") && strcasecmp(part, "iCloud Drive");
}

static int local_directory(int fd) {
    struct statfs fs;
    if (fstatfs(fd, &fs) < 0) return 0;
#ifdef __APPLE__
    if (!(fs.f_flags & MNT_LOCAL) || (strcmp(fs.f_fstypename, "apfs") &&
                                     strcmp(fs.f_fstypename, "hfs"))) return 0;
#else
    if (fs.f_type != EXT4_SUPER_MAGIC && fs.f_type != BTRFS_SUPER_MAGIC &&
        fs.f_type != XFS_SUPER_MAGIC && fs.f_type != TMPFS_MAGIC &&
        fs.f_type != OVERLAYFS_SUPER_MAGIC) return 0;
#endif
    char path[PATH_MAX];
    if (cgm_vault_path(fd, (uint8_t *)path, sizeof(path)) < 0) return 0;
    char *next = path;
    for (char *part; (part = strsep(&next, "/"));) {
        if (!local_name(part)) return 0;
    }
    return 1;
}

#define DIR_FLAGS (O_RDONLY | O_DIRECTORY | O_CLOEXEC | O_NOFOLLOW)

int cgm_vault_open_directory(const uint8_t *path, size_t len) {
    char buffer[PATH_MAX];
    if (!len || len >= sizeof(buffer) || memchr(path, 0, len)) return -1;
    memcpy(buffer, path, len);
    buffer[len] = 0;
    int fd = open(buffer[0] == '/' ? "/" : ".", DIR_FLAGS);
    if (fd < 0) return -1;
    char *next = buffer;
    for (char *part; (part = strsep(&next, "/"));) {
        if (!*part || !strcmp(part, ".")) continue;
        int child = !strcmp(part, "..") ? -1 : openat(fd, part, DIR_FLAGS);
        close(fd);
        if (child < 0) return -1;
        fd = child;
    }
    if (local_directory(fd)) return fd;
    close(fd);
    return -1;
}

// Never admit Linux tmpfs for campaign storage, even if suitable for IPC.
// Linux overlayfs is supported for disposable headless checks only. Neither
// the mount type nor a successful sync qualifies its backing store as durable.
int cgm_vault_storage(const uint8_t *path, size_t len) {
    int fd = cgm_vault_open_directory(path, len);
#ifndef __APPLE__
    struct statfs fs;
    if (fd >= 0 && (fstatfs(fd, &fs) < 0 || fs.f_type == TMPFS_MAGIC)) {
        close(fd);
        return -1;
    }
#endif
    return fd;
}

// All names passed to *at are single components, even on error paths.
static int component(const uint8_t *bytes, size_t len, char name[NAME_MAX + 1]) {
    if (!len || len > NAME_MAX || memchr(bytes, 0, len) || memchr(bytes, '/', len)) return -1;
    memcpy(name, bytes, len);
    name[len] = 0;
    return !strcmp(name, ".") || !strcmp(name, "..") ? -1 : 0;
}

int cgm_vault_private(int fd) {
    struct stat st;
    return fstat(fd, &st) == 0 && S_ISDIR(st.st_mode) && st.st_uid == geteuid() &&
           (st.st_mode & 0777) == 0700;
}

int cgm_vault_mkdir(int parent, const uint8_t *bytes, size_t len) {
    char name[NAME_MAX + 1];
    if (component(bytes, len, name)) return -1;
    return mkdirat(parent, name, 0700);
}

int cgm_vault_child(int parent, const uint8_t *bytes, size_t len) {
    char name[NAME_MAX + 1];
    if (component(bytes, len, name)) return -1;
    int fd = openat(parent, name, DIR_FLAGS);
    if (fd < 0) return -1;
    struct stat st, dir;
    if (cgm_vault_private(fd) && fstat(fd, &st) == 0 && fstat(parent, &dir) == 0 &&
        st.st_dev == dir.st_dev) return fd;
    close(fd);
    return -1;
}

int cgm_vault_file(int parent, const uint8_t *bytes, size_t len, int create, int allow_read) {
    char name[NAME_MAX + 1];
    if (component(bytes, len, name)) return -1;
    struct stat prev, st, dir;
    if (!create) {
        if (fstatat(parent, name, &prev, AT_SYMLINK_NOFOLLOW) < 0)
            return errno == ENOENT ? -2 : -1;
        if (!S_ISREG(prev.st_mode)) return -1;
    }
    int flags = create ? O_RDWR | O_CREAT | O_EXCL : O_RDONLY;
    int fd = openat(parent, name, flags | O_CLOEXEC | O_NOFOLLOW | O_NONBLOCK, 0600);
    if (fd < 0) return -1;
    mode_t forbidden = allow_read ? 07133 : 07177;
    if (fstat(fd, &st) == 0 && fstat(parent, &dir) == 0 && st.st_dev == dir.st_dev &&
        S_ISREG(st.st_mode) && st.st_uid == geteuid() && !(st.st_mode & forbidden) &&
        st.st_nlink == 1 && (create || (prev.st_dev == st.st_dev && prev.st_ino == st.st_ino))) {
        return fd;
    }
    close(fd);
    return -1;
}

// NUL-separated raw names. Neither a full buffer nor a readdir error is EOF.
int cgm_vault_list(int parent, uint8_t *out, size_t capacity) {
    int fd = openat(parent, ".", DIR_FLAGS);
    if (fd < 0) return -1;
    DIR *dir = fdopendir(fd);
    if (!dir) { close(fd); return -1; }
    size_t used = 0;
    int result = -1;
    for (;;) {
        errno = 0;
        struct dirent *entry = readdir(dir);
        if (!entry) {
            if (!errno && used <= INT_MAX) result = (int)used;
            break;
        }
        const char *name = entry->d_name;
        if (!strcmp(name, ".") || !strcmp(name, "..")) continue;
        size_t n = strlen(name) + 1;
        if (n > capacity - used) break;
        memcpy(out + used, name, n);
        used += n;
    }
    return closedir(dir) == 0 ? result : -1;
}

int64_t cgm_vault_size(int fd) {
    struct stat st;
    return fstat(fd, &st) < 0 ? -1 : st.st_size;
}

// The owner holds both locks. Also refuse in-place changes during a file read.
static int unchanged(int fd, const struct stat *before) {
    struct stat after;
    if (fstat(fd, &after) < 0 || after.st_nlink != 1 || before->st_size != after.st_size) return 0;
#ifdef __APPLE__
    return before->st_ctimespec.tv_sec == after.st_ctimespec.tv_sec &&
           before->st_ctimespec.tv_nsec == after.st_ctimespec.tv_nsec;
#else
    return before->st_ctim.tv_sec == after.st_ctim.tv_sec &&
           before->st_ctim.tv_nsec == after.st_ctim.tv_nsec;
#endif
}

int cgm_vault_read(int fd, uint8_t *out, size_t len) {
    struct stat st;
    if (fstat(fd, &st) < 0 || st.st_size != (int64_t)len) return -1;
    size_t pos = 0;
    while (pos < len) {
        ssize_t n = pread(fd, out + pos, len - pos, (off_t)pos);
        if (n < 0 && errno == EINTR) continue;
        if (n <= 0) return -1;
        pos += (size_t)n;
    }
    return unchanged(fd, &st) ? 0 : -1;
}

int cgm_vault_write(int fd, const uint8_t *bytes, size_t len) {
    while (len) {
        ssize_t n = write(fd, bytes, len);
        if (n < 0 && errno == EINTR) continue;
        if (n <= 0) return -1;
        bytes += n;
        len -= (size_t)n;
    }
    return 0;
}

// SHA-256 over an exact-size file, optionally copying the same bytes to a new fd.
int cgm_vault_stream(int fd, int dst, uint64_t len, uint8_t *out, size_t capacity) {
    struct stat st;
    if (capacity != 32 || len > INT64_MAX || fstat(fd, &st) < 0 || st.st_size != (int64_t)len) return -1;
    int result = -1;
#ifdef __APPLE__
    CC_SHA256_CTX ctx;
    CC_SHA256_Init(&ctx);
#else
    EVP_MD_CTX *ctx = EVP_MD_CTX_new();
    if (!ctx || EVP_DigestInit_ex(ctx, EVP_sha256(), NULL) != 1) goto done;
#endif
    uint8_t buf[65536];
    uint64_t pos = 0;
    while (pos < len) {
        size_t count = len - pos > sizeof(buf) ? sizeof(buf) : (size_t)(len - pos);
        ssize_t n = pread(fd, buf, count, (off_t)pos);
        if (n < 0 && errno == EINTR) continue;
        if (n <= 0 || (dst >= 0 && cgm_vault_write(dst, buf, (size_t)n) < 0)) goto done;
#ifdef __APPLE__
        CC_SHA256_Update(&ctx, buf, (CC_LONG)n);
#else
        if (EVP_DigestUpdate(ctx, buf, (size_t)n) != 1) goto done;
#endif
        pos += (uint64_t)n;
    }
    if (!unchanged(fd, &st)) goto done;
#ifdef __APPLE__
    CC_SHA256_Final(out, &ctx);
#else
    if (EVP_DigestFinal_ex(ctx, out, NULL) != 1) goto done;
#endif
    result = 0;
done:
#ifndef __APPLE__
    EVP_MD_CTX_free(ctx);
#endif
    return result;
}

int cgm_vault_sync(int fd) {
#ifdef __APPLE__
    struct stat st;
    if (fstat(fd, &st) < 0) return -1;
    if (S_ISREG(st.st_mode)) return fcntl(fd, F_FULLFSYNC);
#endif
    return fsync(fd);
}

int cgm_vault_rename(int dir, const uint8_t *from, size_t flen, const uint8_t *to, size_t tlen) {
    char a[NAME_MAX + 1], b[NAME_MAX + 1];
    if (component(from, flen, a) || component(to, tlen, b) || !local_name(b)) return -1;
#ifdef __APPLE__
    int result = renameatx_np(dir, a, dir, b, RENAME_EXCL);
#else
    int result = (int)syscall(SYS_renameat2, dir, a, dir, b, RENAME_NOREPLACE);
#endif
    return result == 0 ? 0 : (errno == EEXIST ? 1 : -1);
}

int cgm_vault_unlink(int parent, const uint8_t *bytes, size_t len, int directory) {
    char name[NAME_MAX + 1];
    if (component(bytes, len, name)) return -1;
    return unlinkat(parent, name, directory ? AT_REMOVEDIR : 0);
}

void cgm_vault_close(int fd) { close(fd); }
