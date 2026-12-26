#define _GNU_SOURCE
#define _DARWIN_C_SOURCE
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <poll.h>
#include <signal.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/file.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/un.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>
#ifdef __APPLE__
#include <mach-o/dyld.h>
#define RUN_PARENT "/private/tmp"
#else
#include <sys/syscall.h>
#define RUN_PARENT "/tmp"
#endif

// The vault's physical, no-symlink directory walker also enforces the local
// filesystem allowlist. No ownership descriptor crosses exec.
extern int cgm_vault_open_directory(const uint8_t *, size_t);

static int copy_text(char *dst, size_t capacity, const uint8_t *src, size_t len) {
    if (!len || len >= capacity || memchr(src, 0, len)) return -1;
    memcpy(dst, src, len);
    dst[len] = 0;
    return 0;
}

void cgm_ipc_close(int fd) {
    if (fd >= 0) close(fd);
}

static int reject(int fd) {
    cgm_ipc_close(fd);
    return -1;
}

static int private_mode(const struct stat *st, mode_t mode) {
    return st->st_uid == geteuid() && (st->st_mode & 07777) == mode;
}

int cgm_ipc_root(const uint8_t *path, size_t len) {
    int fd = cgm_vault_open_directory(path, len);
    struct stat st;
    if (fd < 0 || fstat(fd, &st) || !private_mode(&st, 0700)) return reject(fd);
    return fd;
}

// One location per OS account. Neither environment variables nor campaign
// content can redirect a second candidate to another election directory.
static void runtime_path(char *out, size_t len) {
    snprintf(out, len, RUN_PARENT "/cgm-%lu", (unsigned long)geteuid());
}

int cgm_ipc_runtime(int create) {
    char path[64];
    runtime_path(path, sizeof path);
    if (create && mkdir(path, 0700) && errno != EEXIST) return -1;
    return cgm_ipc_root((const uint8_t *)path, strlen(path));
}

// Only the elected owner creates pipes. Proof bytes never enter a regular
// file. A descriptor and its directory entry must still name the same FIFO.
static int checked_fifo(int dir, const char *name, int fd) {
    struct stat a, b;
    if (fstatat(dir, name, &a, AT_SYMLINK_NOFOLLOW) ||
        !S_ISFIFO(a.st_mode) || a.st_nlink != 1 || !private_mode(&a, 0600)) return 0;
    return fd < 0 || (fstat(fd, &b) == 0 && a.st_dev == b.st_dev && a.st_ino == b.st_ino);
}

void cgm_ipc_retire_binding(int dir, const uint8_t *name, size_t len, int fd) {
    char path[96];
    if (!copy_text(path, sizeof path, name, len) && !strchr(path, '/') && checked_fifo(dir, path, fd))
        unlinkat(dir, path, 0);
    cgm_ipc_close(fd);
}

int cgm_ipc_offer(int dir, const uint8_t *name, size_t len, const uint8_t *bytes, size_t size) {
    char path[96];
    if (copy_text(path, sizeof path, name, len) || strchr(path, '/') || !size || size > 8192 ||
        mkfifoat(dir, path, 0600)) return -1;
    // Hold both ends without waiting for the reader. No descriptor crosses
    // exec. The owner polls the remaining byte count and closes once drained.
    int fd = openat(dir, path, O_RDWR | O_CLOEXEC | O_NOFOLLOW | O_NONBLOCK);
    if (fd >= 0 && checked_fifo(dir, path, fd) && write(fd, bytes, size) == (ssize_t)size) return fd;
    cgm_ipc_retire_binding(dir, name, len, fd);
    return -1;
}

int cgm_ipc_pending_binding(int fd) {
    struct pollfd p = {.fd = fd, .events = POLLIN};
    if (poll(&p, 1, 0) < 0 || (p.revents & (POLLERR | POLLNVAL))) return -1;
    return (p.revents & POLLIN) != 0;
}

// A crash discards all proof bytes. Remove only this package's stale
// private pipe entries after both locks are held, never unrelated paths.
void cgm_ipc_retire_stale(int dir, const uint8_t *key, size_t len) {
    char prefix[64];
    if (len >= 48 || copy_text(prefix, sizeof prefix, key, len) ||
        strspn(prefix, "0123456789-") != len) return;
    memcpy(prefix + len, ".grant.", 8);
    len += 7;
    int fd = openat(dir, ".", O_RDONLY | O_DIRECTORY | O_CLOEXEC);
    if (fd < 0) return;
    DIR *entries = fdopendir(fd);
    if (!entries) { close(fd); return; }
    struct dirent *entry;
    while ((entry = readdir(entries))) {
        const char *name = entry->d_name;
        if (!strncmp(name, prefix, len) && strlen(name) == len + 32 &&
            strspn(name + len, "0123456789abcdef") == 32 && checked_fifo(dir, name, -1))
            unlinkat(dir, name, 0);
    }
    closedir(entries);
}

int cgm_ipc_file(int dir, const uint8_t *name, size_t len, int create) {
    char path[96];
    if (copy_text(path, sizeof path, name, len) || strchr(path, '/')) return -1;
    int flags = O_CLOEXEC | O_NOFOLLOW | O_NONBLOCK | (create ? O_RDWR | O_CREAT : O_RDONLY);
    int fd = openat(dir, path, flags, 0600);
#ifdef __APPLE__
    // Concurrent gate creation can return ENOENT on Darwin. Try the winner's file once.
    if (fd < 0 && create && errno == ENOENT) fd = openat(dir, path, flags & ~O_CREAT);
#endif
    struct stat st, parent;
    if (fd < 0 || fstat(fd, &st) || fstat(dir, &parent) || !S_ISREG(st.st_mode) ||
        st.st_dev != parent.st_dev || st.st_nlink != 1 || !private_mode(&st, 0600))
        return reject(fd);
    return fd;
}

int cgm_ipc_lock(int fd) {
    if (flock(fd, LOCK_EX | LOCK_NB) == 0) return 1;
    return errno == EWOULDBLOCK ? 0 : -1;
}

static int identity(const struct stat *st, uint8_t *out, size_t size) {
    int n = snprintf((char *)out, size, "%llu-%llu",
        (unsigned long long)st->st_dev, (unsigned long long)st->st_ino);
    return n > 0 && (size_t)n < size ? n : -1;
}

int cgm_ipc_id(int fd, uint8_t *out, size_t size) {
    struct stat st;
    return fstat(fd, &st) ? -1 : identity(&st, out, size);
}

int cgm_ipc_same(int a, int b) {
    struct stat x, y;
    return fstat(a, &x) == 0 && fstat(b, &y) == 0 &&
           x.st_dev == y.st_dev && x.st_ino == y.st_ino;
}

int cgm_ipc_put(int fd, const uint8_t *buf, size_t len) {
    return ftruncate(fd, 0) == 0 && pwrite(fd, buf, len, 0) == (ssize_t)len;
}

int cgm_ipc_get(int fd, uint8_t *out, size_t len) {
    ssize_t n = pread(fd, out, len, 0);
    return n > 0 && (size_t)n < len ? (int)n : -1;
}

static int address(struct sockaddr_un *addr, const uint8_t *key, size_t len) {
    char root[64], name[48];
    if (copy_text(name, sizeof name, key, len) || strspn(name, "0123456789-") != len)
        return -1;
    runtime_path(root, sizeof root);
    memset(addr, 0, sizeof *addr);
    addr->sun_family = AF_UNIX;
#ifdef __APPLE__
    addr->sun_len = sizeof *addr;
#endif
    int n = snprintf(addr->sun_path, sizeof addr->sun_path, "%s/%s.sock", root, name);
    return n > 0 && (size_t)n < sizeof addr->sun_path ? 0 : -1;
}

int cgm_ipc_endpoint(const uint8_t *key, size_t len, uint8_t *out, size_t size) {
    struct sockaddr_un addr;
    struct stat st;
    if (address(&addr, key, len)) return -1;
    if (lstat(addr.sun_path, &st)) return errno == ENOENT ? 0 : -1;
    if (!S_ISSOCK(st.st_mode) || st.st_nlink != 1 || st.st_uid != geteuid()) return -1;
    // A same-account socket can be visible in the 0700 directory for a
    // moment after bind and before chmod. It is never usable in that state.
    if (!private_mode(&st, 0600)) return -2;
    return identity(&st, out, size);
}

int cgm_ipc_unlink(const uint8_t *key, size_t len) {
    struct sockaddr_un addr;
    return address(&addr, key, len) == 0 && unlink(addr.sun_path) == 0;
}

static int nonblocking(int fd) {
    int flags = fcntl(fd, F_GETFL);
    if (flags < 0 || fcntl(fd, F_SETFL, flags | O_NONBLOCK) ||
        fcntl(fd, F_SETFD, FD_CLOEXEC)) return -1;
#ifdef __APPLE__
    int one = 1;
    if (setsockopt(fd, SOL_SOCKET, SO_NOSIGPIPE, &one, sizeof one)) return -1;
    // Let a frame chunk progress without dozens of 8 KiB wakeups on Darwin.
    // Flow control and the receiver's deadline still apply at any buffer size.
    int bytes = 131072;
    (void)setsockopt(fd, SOL_SOCKET, SO_SNDBUF, &bytes, sizeof bytes);
#endif
    return 0;
}

int cgm_ipc_bind(const uint8_t *key, size_t len) {
    struct sockaddr_un addr;
    if (address(&addr, key, len)) return -1;
    int fd = socket(AF_UNIX, SOCK_STREAM, 0);
    if (fd < 0 || nonblocking(fd) || bind(fd, (struct sockaddr *)&addr, sizeof addr))
        return reject(fd);
    if (chmod(addr.sun_path, 0600)) {
        unlink(addr.sun_path);
        return reject(fd);
    }
    return fd;
}

int cgm_ipc_listen(int fd) { return listen(fd, 32); }

int cgm_ipc_pid(void) { return getpid(); }

int cgm_ipc_peer(int fd) {
#ifdef __APPLE__
    uid_t uid;
    gid_t gid;
    pid_t pid;
    socklen_t size = sizeof pid;
    if (getpeereid(fd, &uid, &gid) || uid != geteuid() ||
        getsockopt(fd, SOL_LOCAL, LOCAL_PEERPID, &pid, &size) || size != sizeof pid)
        return -1;
    return pid;
#else
    struct ucred cred;
    socklen_t size = sizeof cred;
    if (getsockopt(fd, SOL_SOCKET, SO_PEERCRED, &cred, &size) ||
        size != sizeof cred || cred.uid != geteuid()) return -1;
    return cred.pid;
#endif
}

// Unnamed socketpairs can lack a peer PID on Darwin. They are created by
// the trusted launcher, never selected via request fields or environment.
int cgm_ipc_stream(int fd) {
    struct sockaddr_un addr;
    socklen_t size = sizeof addr;
    int type;
    socklen_t type_size = sizeof type;
    if (fd < 3 || getpeername(fd, (struct sockaddr *)&addr, &size) ||
        addr.sun_family != AF_UNIX ||
        getsockopt(fd, SOL_SOCKET, SO_TYPE, &type, &type_size) ||
        type != SOCK_STREAM || nonblocking(fd)) return 0;
    return 1;
}

int cgm_ipc_connect(const uint8_t *key, size_t len) {
    struct sockaddr_un addr;
    if (address(&addr, key, len)) return -1;
    int fd = socket(AF_UNIX, SOCK_STREAM, 0);
    if (fd < 0 || nonblocking(fd) || connect(fd, (struct sockaddr *)&addr, sizeof addr))
        return reject(fd);
    return fd;
}

int cgm_ipc_accept(int listener) {
    int fd = accept(listener, NULL, NULL);
    if (fd < 0 || nonblocking(fd) || cgm_ipc_peer(fd) < 1) return reject(fd);
    return fd;
}

uint64_t cgm_ipc_clock(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return ts.tv_sec * UINT64_C(1000) + ts.tv_nsec / 1000000;
}

_Static_assert(ATOMIC_INT_LOCK_FREE == 2, "signal handler requires lock-free atomic int");
static atomic_int stopping;
static void request_stop(int sig) {
    (void)sig;
    atomic_store_explicit(&stopping, 1, memory_order_relaxed);
}

int cgm_ipc_interrupts(void) {
    struct sigaction action = {0};
    action.sa_handler = request_stop;
    sigemptyset(&action.sa_mask);
    return sigaction(SIGINT, &action, NULL) == 0 && sigaction(SIGTERM, &action, NULL) == 0;
}

int cgm_ipc_stopping(void) { return atomic_load_explicit(&stopping, memory_order_relaxed); }

// Translate platform poll flags. Bit 0 read, bit 1 write, bit 2 terminal.
int cgm_ipc_poll(const int *fds, size_t count, uint8_t *events, size_t n, int timeout) {
    struct pollfd items[128];
    if (count > 128 || n != count) return -1;
    for (size_t i = 0; i < count; i++) {
        items[i].fd = fds[i];
        items[i].events = (events[i] & 1 ? POLLIN : 0) | (events[i] & 2 ? POLLOUT : 0);
        items[i].revents = 0;
    }
    int rc = poll(items, (nfds_t)count, timeout);
    if (rc < 0 && errno != EINTR) return -1;
    for (size_t i = 0; i < count; i++) {
        int flags = items[i].revents;
        events[i] = (flags & POLLIN ? 1 : 0) | (flags & POLLOUT ? 2 : 0) |
                    (flags & (POLLERR | POLLHUP | POLLNVAL) ? 4 : 0);
    }
    return rc < 0 ? 0 : rc;
}

// Check even when there are complete frames already buffered in Blood.
int cgm_ipc_alive(int fd) {
    struct pollfd p = { .fd = fd, .events = POLLIN };
#ifdef POLLRDHUP
    p.events |= POLLRDHUP;
#endif
    if (fd < 0 || poll(&p, 1, 0) < 0 || (p.revents & ~POLLIN)) return 0;
    uint8_t byte;
    ssize_t n = recv(fd, &byte, 1, MSG_PEEK | MSG_DONTWAIT);
    return n > 0 || (n < 0 && errno == EAGAIN);
}

static int result(ssize_t n) {
    if (n < 0 && (errno == EAGAIN || errno == EINTR)) return -2;
    return (int)n;
}

int cgm_ipc_read(int fd, uint8_t *buf, size_t len) {
    return result(read(fd, buf, len));
}

int cgm_ipc_write(int fd, const uint8_t *buf, size_t len) {
    if (fd == STDOUT_FILENO) return result(write(fd, buf, len));
#ifdef __APPLE__
    return result(send(fd, buf, len, 0));
#else
    return result(send(fd, buf, len, MSG_NOSIGNAL));
#endif
}

int cgm_ipc_finish(int fd) { return shutdown(fd, SHUT_WR); }

int cgm_ipc_exe(uint8_t *out, size_t capacity) {
#ifdef __APPLE__
    char path[PATH_MAX], resolved[PATH_MAX];
    uint32_t size = sizeof path;
    if (_NSGetExecutablePath(path, &size) || !realpath(path, resolved)) return -1;
    size_t len = strlen(resolved);
    if (!len || len >= capacity) return -1;
    memcpy(out, resolved, len);
    return (int)len;
#else
    ssize_t len = readlink("/proc/self/exe", (char *)out, capacity);
    return len > 0 && (size_t)len < capacity ? (int)len : -1;
#endif
}

// No shell, credentials or inherited handles. The owner gets no control
// descriptor. Only an explicitly launched sibling gets one endpoint on 3.
int cgm_ipc_spawn(const uint8_t *exe, size_t n, const uint8_t *path, size_t len,
                  int trusted, int *pid) {
    char binary[PATH_MAX], package[PATH_MAX];
    int pair[2] = {-1, -1};
    if (copy_text(binary, sizeof binary, exe, n) || binary[0] != '/' ||
        (len && copy_text(package, sizeof package, path, len)) || access(binary, X_OK)) return -1;
    if (trusted && socketpair(AF_UNIX, SOCK_STREAM, 0, pair)) return -1;
    if (trusted && nonblocking(pair[0])) {
        close(pair[1]);
        return reject(pair[0]);
    }
    long limit = sysconf(_SC_OPEN_MAX);
    if (limit < 4) {
        cgm_ipc_close(pair[1]);
        return reject(pair[0]);
    }
    char *argv[] = {binary, len ? package : NULL, NULL};
    char *envp[] = {"PATH=/usr/bin:/bin", NULL, NULL, NULL};
    char state[4096 + sizeof "CGM_STATE_DIR="];
    // Only the owner and GM use the account's offline diagnostics settings.
    // The player has no package argument and receives none of this state.
    if (len) {
        const char *root = getenv("CGM_STATE_DIR");
        const char *key = root ? "CGM_STATE_DIR" : "HOME";
        if (!root) root = getenv("HOME");
        int next = 1;
        if (root && strlen(root) <= 4096) {
            snprintf(state, sizeof state, "%s=%s", key, root);
            envp[next++] = state;
        }
        const char *opt = getenv("CGM_DIAGNOSTICS");
        if (opt) envp[next] = !strcmp(opt, "1") ? "CGM_DIAGNOSTICS=1" : "CGM_DIAGNOSTICS=0";
    }
    pid_t child = fork();
    if (child == 0) {
        // Only async-signal-safe calls between fork and exec.
        if (setsid() < 0 || (trusted && chdir("/"))) _exit(127);
        if (trusted && dup2(pair[1], 3) < 0) _exit(127);
        int devnull = open("/dev/null", O_RDWR);
        if (devnull < 0) _exit(127);
        for (int i = 0; i < 3; i++) if (dup2(devnull, i) < 0) _exit(127);
        int first = trusted ? 4 : 3;
#ifdef SYS_close_range
        if (syscall(SYS_close_range, first, ~0U, 0) < 0)
#endif
            for (int fd = first; fd < limit; fd++) close(fd);
        execve(binary, argv, envp);
        _exit(127);
    }
    cgm_ipc_close(pair[1]);
    if (child < 0) return reject(pair[0]);
    *pid = child;
    return trusted ? pair[0] : 0;
}

int cgm_ipc_child_exit(int pid) {
    int status;
    if (pid <= 0 || waitpid(pid, &status, WNOHANG) != pid) return -1;
    return WIFEXITED(status) ? WEXITSTATUS(status) : 1;
}

int cgm_ipc_reap(int pid) {
    return cgm_ipc_child_exit(pid) >= 0;
}
