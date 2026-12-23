// Unix primitives missing from the pinned high-level process interface.
// No campaign or RPC knowledge. Compiled only in tests/workspace.blood.
#define _GNU_SOURCE
#define _DARWIN_C_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <poll.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/file.h>
#include <sys/resource.h>
#ifdef __linux__
#include <sys/prctl.h>
#endif
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/un.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

#define STR(x) const char *x, size_t x##_n
static int path_ok(STR(s)) { return s_n && !s[s_n-1] && strlen(s) == s_n - 1; }
uint64_t cgm_test_ns(void) {
    struct timespec t;
    if (clock_gettime(CLOCK_MONOTONIC, &t)) abort();
    return (uint64_t)t.tv_sec * 1000000000 + t.tv_nsec;
}
void cgm_test_sleep(uint64_t ms) {
    struct timespec t = { (time_t)(ms / 1000), (long)(ms % 1000) * 1000000 };
    while (nanosleep(&t, &t) && errno == EINTR) {}
}
int cgm_test_uid(void) { return (int)geteuid(); }
int cgm_test_pid(void) { return getpid(); }
int cgm_test_xfsz(void) { return SIGXFSZ; }
int cgm_test_suspend(int pid) {
    if (pid <= 0 || kill(pid, SIGSTOP)) return -1;
    uint64_t end = cgm_test_ns() + 10000000000ULL;
    while (cgm_test_ns() < end) {
        int status;
        pid_t ret = waitpid(pid, &status, WUNTRACED | WNOHANG);
        if (ret > 0) return WIFSTOPPED(status) && WSTOPSIG(status) == SIGSTOP ? 0 : -1;
        if (ret < 0 && errno != EINTR) return -1;
        cgm_test_sleep(1);
    }
    return -1;
}
int cgm_test_resume(int pid) { return pid > 0 ? kill(pid, SIGCONT) : -1; }
int cgm_test_prepare(void) {
    umask(077);
    return signal(SIGPIPE, SIG_IGN) != SIG_ERR;
}

int cgm_test_pair(int sock, int *out, size_t n) {
    if (n != 2) return -1;
    return sock ? socketpair(AF_UNIX, SOCK_STREAM, 0, out) : pipe(out);
}
int cgm_test_close(int fd) { return close(fd); }
int cgm_test_shutdown(int fd, int how) { return shutdown(fd, how); }
int cgm_test_poll(const int *fds, size_t n, int timeout) {
    struct pollfd p[32];
    if (n > 32 || timeout < 0) return -1;
    for (size_t i=0; i<n; i++) p[i] = (struct pollfd){fds[i], POLLIN, 0};
    uint64_t end = cgm_test_ns() + (uint64_t)timeout * 1000000;
    int rc;
    for (;;) {
        rc = poll(p, n, timeout);
        if (rc >= 0 || errno != EINTR) break;
        uint64_t t = cgm_test_ns();
        if (t >= end) return 0;
        timeout = (int)((end - t + 999999) / 1000000);
    }
    if (rc <= 0) return rc;
    for (size_t i=0; i<n; i++) if (p[i].revents) return (int)i + 1;
    return -1;
}
int cgm_test_read(int fd, uint8_t *buf, size_t n) {
    ssize_t r;
    do { r = read(fd, buf, n); } while (r < 0 && errno == EINTR);
    if (r < 0 && errno == ECONNRESET) return -2;
    return (int)r;
}
int cgm_test_write(int fd, const uint8_t *buf, size_t n, int timeout) {
    int flags = fcntl(fd, F_GETFL);
    if (flags < 0 || fcntl(fd, F_SETFL, flags | O_NONBLOCK)) return -1;
    uint64_t end = cgm_test_ns() + (uint64_t)timeout * 1000000;
    int broken = 0;
    while (n) {
        struct pollfd p = {fd, POLLOUT, 0};
        uint64_t t = cgm_test_ns();
        if (t >= end || poll(&p, 1, (int)((end-t)/1000000+1)) <= 0) break;
        ssize_t r = write(fd, buf, n);
        if (r < 0 && (errno == EINTR || errno == EAGAIN)) continue;
        if (r <= 0) { broken = r < 0 && (errno == EPIPE || errno == ECONNRESET); break; }
        buf += r;
        n -= (size_t)r;
    }
    if (fcntl(fd, F_SETFL, flags)) return -1;
    return broken ? -2 : n ? -1 : 0;
}
int cgm_test_signal(int pid, int sig) {
    return pid > 0 ? kill(pid, sig) : -1;
}
int cgm_test_wait(int pid, int *code) {
    if (pid <= 0) return -1;
    int status;
    pid_t p;
    do { p = waitpid(pid, &status, WNOHANG); } while (p < 0 && errno == EINTR);
    if (p <= 0) return (int)p;
    *code = WIFEXITED(status) ? WEXITSTATUS(status) : -WTERMSIG(status);
    return 1;
}
int cgm_test_alive(int pid) {
    siginfo_t info = {0};
    return pid > 0 && !waitid(P_PID, (id_t)pid, &info, WEXITED|WNOHANG|WNOWAIT) && !info.si_pid;
}
int cgm_test_capture(STR(path)) {
    if (!path_ok(path, path_n)) return -1;
    int fd = open(path, O_RDWR|O_CREAT|O_EXCL|O_NOFOLLOW, 0600);
    if (fd >= 0 && unlink(path)) { close(fd); return -1; }
    return fd;
}
int cgm_test_rewind(int fd) { return lseek(fd, 0, SEEK_SET) < 0 ? -1 : 0; }

// Only the declared descriptors survive exec, even if a source overlaps a
// destination. Environment is always explicit. Limits affect only this child.
static int split(STR(data), char **v) {
    size_t i = 0;
    while (data_n) {
        if (i == 255 || data[data_n-1]) return -1;
        v[i++] = (char *)data;
        size_t used = strlen(data) + 1;
        data += used;
        data_n -= used;
    }
    v[i] = NULL;
    return 0;
}
int cgm_test_spawn(STR(cwd), STR(args), STR(env), const int *fds, size_t n,
                   uint64_t size, int fatal, int barrier) {
    char *argv[256], *envp[256];
    if (!path_ok(cwd, cwd_n) || split(args,args_n,argv) || !argv[0] ||
        split(env,env_n,envp) || n < 3 || n > 32) return -1;
    int high[32];
    pid_t child = fork();
    if (child) return child;
    for (size_t i=0; i<n; i++) if ((high[i] = fcntl(fds[i], F_DUPFD, 32)) < 0) _exit(126);
    for (size_t i=0; i<n; i++) if (dup2(high[i], (int)i) < 0) _exit(126);
#ifdef __APPLE__
    int top = getdtablesize();
    for (int i=(int)n; i<top; i++) close(i);
#else
    if (close_range((unsigned)n, ~0u, 0)) {
        long top = sysconf(_SC_OPEN_MAX);
        if (top < 0) _exit(126);
        for (int i=(int)n; i<top; i++) close(i);
    }
#endif
    if (chdir(cwd) || signal(SIGPIPE, SIG_DFL) == SIG_ERR) _exit(126);
    if (size) {
        struct rlimit cap = { size, size }, none = {0, 0};
        if (setrlimit(RLIMIT_FSIZE, &cap) || setrlimit(RLIMIT_CORE, &none) ||
            signal(SIGXFSZ, fatal ? SIG_DFL : SIG_IGN) == SIG_ERR) _exit(126);
    }
    char go;
    if (barrier && read(0, &go, 1) != 1) _exit(126);
    execve(argv[0], argv, envp);
    _exit(127);
}

int cgm_test_chmod(STR(path), int mode) { return path_ok(path,path_n) ? chmod(path, mode) : -1; }
int cgm_test_fifo(STR(path)) { return path_ok(path,path_n) ? mkfifo(path, 0600) : -1; }
int cgm_test_lock(STR(path)) {
    if (!path_ok(path,path_n)) return -1;
    int fd = open(path, O_RDONLY | O_NOFOLLOW);
    if (fd >= 0 && flock(fd, LOCK_EX | LOCK_NB)) {
        int busy = errno == EWOULDBLOCK;
        close(fd);
        return busy ? -2 : -1;
    }
    return fd;
}
int cgm_test_socket(STR(path), int server) {
    struct sockaddr_un addr = {0};
    if (!path_ok(path,path_n) || path_n > sizeof(addr.sun_path)) return -1;
    addr.sun_family = AF_UNIX;
    memcpy(addr.sun_path, path, path_n);
#ifdef __APPLE__
    addr.sun_len = sizeof(addr);
#endif
    int fd = socket(AF_UNIX, SOCK_STREAM, 0);
    if (fd < 0) return -1;
    if (server ? (bind(fd,(struct sockaddr *)&addr,sizeof(addr)) || (server == 1 && listen(fd,8))) :
                 connect(fd,(struct sockaddr *)&addr,sizeof(addr))) {
        close(fd);
        return -1;
    }
    return fd;
}
int cgm_test_accept(int fd) {
    if (cgm_test_poll(&fd, 1, 30000) != 1) return -1;
    int flags = fcntl(fd, F_GETFL);
    if (flags < 0 || fcntl(fd, F_SETFL, flags | O_NONBLOCK)) return -1;
    int peer = accept(fd, NULL, NULL);
    if (fcntl(fd, F_SETFL, flags)) return -1;
    if (peer >= 0 && fcntl(peer, F_SETFL, 0)) { close(peer); return -1; }
    return peer;
}
int cgm_test_peer(int fd) {
#ifdef __APPLE__
    pid_t pid = 0;
    socklen_t n = sizeof(pid);
    return getsockopt(fd, SOL_LOCAL, LOCAL_PEERPID, &pid, &n) ? -1 : pid;
#else
    struct ucred cred;
    socklen_t n = sizeof(cred);
    return getsockopt(fd, SOL_SOCKET, SO_PEERCRED, &cred, &n) ? -1 : cred.pid;
#endif
}

// The supervisor has only one direct child. Kill its isolated process group
// on interruption or assertion failure while the leader is still waitable.
static volatile sig_atomic_t supervised;
static void cancel_trial(int sig) {
    (void)sig;
    int saved = errno;
    if (supervised > 0) (void)kill(-supervised, SIGKILL);
    errno = saved;
}
int cgm_test_guard(void) {
#ifdef __linux__
    // CLI-elected owners detach in setsid(). Adopt and reap them here, even
    // in containers whose PID 1 never waits for orphaned grandchildren.
    if (prctl(PR_SET_CHILD_SUBREAPER, 1, 0, 0, 0)) return -1;
#endif
    sigset_t blocked, prior;
    sigemptyset(&blocked);
    sigaddset(&blocked, SIGINT);
    sigaddset(&blocked, SIGTERM);
    sigaddset(&blocked, SIGHUP);
    if (sigprocmask(SIG_BLOCK, &blocked, &prior)) return -1;
    pid_t leader = fork();
    if (leader < 0) return -1;
    if (!leader) {
        if (setpgid(0, 0) || sigprocmask(SIG_SETMASK, &prior, NULL)) _exit(125);
        alarm(1800); // Last resort for a stuck driver or platform call.
        return 0;
    }
    (void)setpgid(leader, leader);
    supervised = leader;
    if (signal(SIGINT, cancel_trial) == SIG_ERR || signal(SIGTERM, cancel_trial) == SIG_ERR ||
        signal(SIGHUP, cancel_trial) == SIG_ERR || sigprocmask(SIG_SETMASK, &prior, NULL)) {
        (void)kill(leader, SIGKILL);
    }
    siginfo_t status = {0};
    int result;
    do { result = waitid(P_PID, (id_t)leader, &status, WEXITED | WNOWAIT); }
    while (result && errno == EINTR);
    supervised = 0;
    if (result || status.si_pid != leader) _exit(125);
    if (status.si_code != CLD_EXITED || status.si_status) (void)kill(-leader, SIGKILL);
    pid_t waited;
    do { waited = waitpid(leader, NULL, 0); } while (waited < 0 && errno == EINTR);
    if (waited != leader) _exit(125);
#ifdef __linux__
    uint64_t deadline = cgm_test_ns() + 30000000000ULL;
    for (;;) {
        waited = waitpid(-1, NULL, WNOHANG);
        if (waited < 0 && errno == ECHILD) break;
        if ((waited < 0 && errno != EINTR) || cgm_test_ns() >= deadline) _exit(125);
        if (!waited) cgm_test_sleep(10);
    }
#endif
    // Positive values return the status to the supervisor, which checks
    // fixture locks before the shell is allowed to delete the directory.
    return 1 + (status.si_code == CLD_EXITED ? status.si_status : 128 + status.si_status);
}

#ifdef __APPLE__
#include <mach-o/dyld.h>
#endif
int cgm_test_exe(char *buf, size_t n) {
#ifdef __APPLE__
    uint32_t size = (uint32_t)n;
    if (_NSGetExecutablePath(buf, &size)) return -1;
    return (int)strlen(buf);
#else
    ssize_t k = readlink("/proc/self/exe", buf, n);
    return k < (ssize_t)n ? (int)k : -1;
#endif
}
int cgm_test_open_fd(int fd) {
    struct stat st;
    return fstat(fd, &st) ? (errno == EBADF ? 0 : -1) : 1;
}
int cgm_test_owned(STR(path), int mode) {
    struct stat st;
    return path_ok(path,path_n) && !lstat(path,&st) && st.st_uid == geteuid()
        && (st.st_mode & 07777) == (mode_t)mode;
}

// Send or receive one inherited descriptor plus one identifying byte on a
// private Unix stream. The test adapter never receives a login proof.
int cgm_test_right(int socket, int descriptor, int tag) {
    union { struct cmsghdr align; unsigned char data[CMSG_SPACE(sizeof(int))]; } control = {0};
    unsigned char byte = descriptor < 0 ? 0 : (unsigned char)tag;
    struct iovec io = { &byte, 1 };
    struct msghdr msg = {0};
    msg.msg_iov = &io;
    msg.msg_iovlen = 1;
    msg.msg_control = control.data;
    msg.msg_controllen = sizeof(control.data);
    struct cmsghdr *header;
    ssize_t n;
    if (descriptor >= 0) {
        header = CMSG_FIRSTHDR(&msg);
        if (!header || cgm_test_open_fd(descriptor) != 1) return -1;
        header->cmsg_level = SOL_SOCKET;
        header->cmsg_type = SCM_RIGHTS;
        header->cmsg_len = CMSG_LEN(sizeof(int));
        memcpy(CMSG_DATA(header), &descriptor, sizeof(int));
        do { n = sendmsg(socket, &msg, 0); } while (n < 0 && errno == EINTR);
        return n == 1 ? 0 : -1;
    }
    if (cgm_test_poll(&socket, 1, 10000) != 1) return -1;
    do { n = recvmsg(socket, &msg, 0); } while (n < 0 && errno == EINTR);
    header = CMSG_FIRSTHDR(&msg);
    if (n != 1 || byte != tag || (msg.msg_flags & (MSG_TRUNC | MSG_CTRUNC)) ||
        !header || header->cmsg_level != SOL_SOCKET || header->cmsg_type != SCM_RIGHTS ||
        header->cmsg_len != CMSG_LEN(sizeof(int)) || CMSG_NXTHDR(&msg, header)) return -1;
    memcpy(&descriptor, CMSG_DATA(header), sizeof(int));
    return descriptor;
}

// Exercise an actual Darwin file-creation denial, keeping vault mode 0700.
// Toggle only UF_IMMUTABLE on the newly created test user's directory.
int cgm_test_immutable(STR(path), int enable) {
#ifdef __APPLE__
    if (!path_ok(path,path_n) || !geteuid()) return -1;
    int fd = open(path, O_RDONLY | O_DIRECTORY | O_NOFOLLOW);
    if (fd < 0) return -1;
    struct stat st;
    int ok = !fstat(fd,&st) && st.st_uid == geteuid() && (st.st_mode & 07777) == 0700;
    if (ok && enable) {
        ok = !(st.st_flags & UF_IMMUTABLE) && !fchflags(fd, st.st_flags | UF_IMMUTABLE);
        if (ok) {
            int probe = openat(fd,"probe",O_WRONLY | O_CREAT | O_EXCL | O_NOFOLLOW,0600);
            ok = probe < 0 && (errno == EPERM || errno == EACCES);
            if (probe >= 0) close(probe);
        }
    } else if (ok && (st.st_flags & UF_IMMUTABLE)) {
        ok = !fchflags(fd, st.st_flags & ~UF_IMMUTABLE);
    }
    close(fd);
    return ok ? 0 : -1;
#else
    (void)path; (void)path_n; (void)enable;
    return -1;
#endif
}
