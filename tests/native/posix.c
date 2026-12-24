// Unix primitives missing from the pinned high-level process interface.
// No campaign or RPC knowledge. Compiled only in tests/workspace.blood.
#define _GNU_SOURCE
#define _DARWIN_C_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <poll.h>
#include <netinet/in.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#ifdef __APPLE__
#include <libproc.h>
#endif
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
int cgm_test_alive(int pid) {
    siginfo_t info = {0};
    // Darwin can report the unconsumed stop even with WEXITED alone.
    // Keep the monitor responsive to the subsequent group kill.
    return pid > 0 && !waitid(P_PID, (id_t)pid, &info, WEXITED|WNOHANG|WNOWAIT) &&
        (!info.si_pid || info.si_code == CLD_STOPPED || info.si_code == CLD_CONTINUED);
}

// Fault injection belongs to the isolated driver. Match the exact executable
// of the only child of our still-waitable test owner before signalling it.
int cgm_test_puzzle_child(int owner, STR(path), int fault) {
#ifdef __APPLE__
    pid_t ids[2];
    char actual[PROC_PIDPATHINFO_MAXSIZE], expected[PATH_MAX];
    if (!cgm_test_alive(owner) || !path_ok(path, path_n) || !realpath(path, expected) ||
        proc_listpids(PROC_PPID_ONLY, owner, ids, sizeof ids) != sizeof(pid_t) || ids[0] <= 1 ||
        proc_pidpath(ids[0], actual, sizeof actual) <= 0 || strcmp(actual, expected)) return -1;
    if (fault && kill(ids[0], fault == 1 ? SIGSTOP : SIGKILL)) return -1;
    return ids[0];
#else
    (void)owner; (void)path; (void)path_n; (void)fault;
    return -1;
#endif
}
int cgm_test_devnull(void) { return open("/dev/null", O_WRONLY | O_CLOEXEC); }
int cgm_test_gone(int pid) { return pid > 1 && kill(pid, 0) < 0 && errno == ESRCH; }

// One helper at a time. A monitor in its own group owns the new session,
// including while the driver is suspended, interrupted or killed. Its private
// control socket closes on driver death. The supervisor requires a completion
// byte after group disappearance before allowing fixture removal.
static int lifetime = -1;
static int monitor = -1, commands = -1;
static int session_action(int pid, char cmd) {
    char ack;
    return pid > 1 && pid == monitor && write(commands,&cmd,1) == 1 &&
        cgm_test_poll(&commands,1,3000) == 1 && read(commands,&ack,1) == 1 && ack == cmd ? 0 : -1;
}
int cgm_test_session_kill(int pid) { return session_action(pid,'K'); }
int cgm_test_session_stop(int pid) { return session_action(pid,'S'); }
int cgm_test_session_alive(int pid) { return session_action(pid,'A') == 0; }

static void close_above(int n) {
#ifdef __APPLE__
    int top = getdtablesize();
    if (top < 0) _exit(126);
    for (int i=n; i<top; i++) close(i);
#else
    if (close_range((unsigned)n, ~0u, 0)) {
        long top = sysconf(_SC_OPEN_MAX);
        if (top < 0) _exit(126);
        for (int i=n; i<top; i++) close(i);
    }
#endif
}

static void session_monitor(pid_t child, int channel) {
    // Keep no client streams (in particular no copy of helper stdin).
    if (dup2(channel,0) < 0 || dup2(lifetime,1) < 0) _exit(125);
    close_above(2);
    int fd = 0, failed = 0;
    uint64_t end = cgm_test_ns() + 4000000000ULL;
    while (cgm_test_alive(child)) {
        if (cgm_test_ns() >= end) { failed = 1; break; }
        int rc = cgm_test_poll(&fd,1,5);
        if (!rc) continue;
        char command;
        if (rc < 0 || read(0,&command,1) != 1 || !cgm_test_alive(child)) { failed = 1; break; }
        if (command == 'S') {
            // WNOWAIT preserves the PID even on an unexpected early exit.
            siginfo_t state = {0};
            if (kill(child,SIGSTOP) || waitid(P_PID,(id_t)child,&state,WSTOPPED|WEXITED|WNOWAIT) ||
                state.si_code != CLD_STOPPED || state.si_status != SIGSTOP) { failed = 1; break; }
        } else if (command == 'K') {
            if (getpgid(child) != child || kill(-child,SIGKILL)) { failed = 1; break; }
        } else if (command != 'A') { failed = 1; break; }
        if (write(0,&command,1) != 1) { failed = 1; break; }
    }
    if (failed) {
        // The direct child is still waitable. It may not have reached setsid.
        (void)kill(child,SIGKILL);
        (void)kill(-child,SIGKILL);
    }
    int status;
    pid_t done;
    do { done = waitpid(child,&status,0); } while (done < 0 && errno == EINTR);
    if (done != child || !kill(-child,0) || errno != ESRCH || write(1,"-",1) != 1) _exit(125);
    if (failed) _exit(125);
    if (WIFEXITED(status)) _exit(WEXITSTATUS(status));
    if (WIFSIGNALED(status) && WTERMSIG(status) == SIGKILL) (void)kill(getpid(), SIGKILL);
    _exit(125);
}

static pid_t start_session(void) {
    int pair[2];
    if (monitor >= 0 || lifetime < 0 || socketpair(AF_UNIX,SOCK_STREAM,0,pair)) return -1;
    pid_t pid = fork();
    if (pid < 0) { close(pair[0]); close(pair[1]); return -1; }
    if (pid) {
        close(pair[1]);
        commands = pair[0];
        monitor = pid;
        return pid;
    }
    close(pair[0]);
    if (setpgid(0,0) || write(lifetime,"+",1) != 1) _exit(125);
    pid_t child = fork();
    if (child < 0) _exit(125);
    if (child) session_monitor(child,pair[1]);
    return 0;
}

static int sessions_closed(int fd) {
    int count = 0;
    char c;
    while (cgm_test_poll(&fd,1,6000) == 1) {
        ssize_t n = read(fd,&c,1);
        if (n == 0) return count == 0;
        if (n < 0) break;
        count += c == '+' ? 1 : -1;
        if (count < 0) break;
    }
    return 0;
}

int cgm_test_wait(int pid, int *code) {
    if (pid <= 0) return -1;
    int status;
    pid_t p;
    do { p = waitpid(pid, &status, WNOHANG); } while (p < 0 && errno == EINTR);
    if (p <= 0) return (int)p;
    if (pid == monitor) { close(commands); monitor = commands = -1; }
    *code = WIFEXITED(status) ? WEXITSTATUS(status) : -WTERMSIG(status);
    return 1;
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
                   uint64_t size, int fatal, int barrier, int session) {
    char *argv[256], *envp[256];
    if (!path_ok(cwd, cwd_n) || split(args,args_n,argv) || !argv[0] ||
        split(env,env_n,envp) || n < 3 || n > 32) return -1;
    int high[32];
    pid_t child = session ? start_session() : fork();
    if (child) return child;
    for (size_t i=0; i<n; i++) if ((high[i] = fcntl(fds[i], F_DUPFD, 32)) < 0) _exit(126);
    for (size_t i=0; i<n; i++) if (dup2(high[i], (int)i) < 0) _exit(126);
    close_above((int)n);
    if (chdir(cwd) || signal(SIGPIPE, SIG_DFL) == SIG_ERR) _exit(126);
    if (session) {
        if (setsid() < 0) _exit(126);
        alarm(4); // Backstop if the driver exits before its 3s watchdog.
    }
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
    int monitors[2];
    if (pipe(monitors)) return -1;
    pid_t leader = fork();
    if (leader < 0) return -1;
    if (!leader) {
        close(monitors[0]);
        lifetime = monitors[1];
        if (setpgid(0, 0) || sigprocmask(SIG_SETMASK, &prior, NULL)) _exit(125);
        alarm(1800); // Last resort for a stuck driver or platform call.
        return 0;
    }
    close(monitors[1]);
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
    if (waited != leader || !sessions_closed(monitors[0])) _exit(125);
    close(monitors[0]);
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

// Gate H dev probe only. A loopback listener and a deliberately inheritable
// socket are negative controls. Neither endpoint is passed to the helper.
int cgm_test_tcp(int *port) {
    int fd = socket(AF_INET, SOCK_STREAM, 0);
    if (fd < 0) return -1;
    if (!*port) return fd;
    struct sockaddr_in a = {0};
#ifdef __APPLE__
    a.sin_len = sizeof(a);
#endif
    a.sin_family = AF_INET;
    a.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    socklen_t n = sizeof(a);
    if (bind(fd, (struct sockaddr *)&a, n) || listen(fd, 1) ||
        getsockname(fd, (struct sockaddr *)&a, &n)) {
        close(fd);
        return -1;
    }
    *port = ntohs(a.sin_port);
    return fd;
}

int cgm_test_ids(STR(path), int *uid, int *gid) {
    if (!path_n) {
        *uid = (int)geteuid();
        *gid = (int)getegid();
        return 0;
    }
    struct stat st;
    if (!path_ok(path,path_n) || lstat(path,&st)) return -1;
    *uid = (int)st.st_uid;
    *gid = (int)st.st_gid;
    return 0;
}
