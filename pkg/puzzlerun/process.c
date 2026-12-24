// macOS process boundary for one precompiled sibling. No paths, environment,
// caller descriptors or code are accepted from the puzzle RPC.
#define _DARWIN_C_SOURCE
#include <stdint.h>
#include <stddef.h>
#ifdef __APPLE__
#include <dispatch/dispatch.h>
#include <errno.h>
#include <fcntl.h>
#include <libproc.h>
#include <limits.h>
#include <mach-o/dyld.h>
#include <poll.h>
#include <signal.h>
#include <spawn.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

// sandbox-exec applies the policy before execvp. No fallback to unconfined play.
static const char profile[] =
    "(version 1)(deny default)(deny dynamic-code-generation)"
    "(import \"dyld-support.sb\")"
    "(allow process-exec (literal (param \"HELPER\")))"
    "(allow file-read* file-map-executable (literal (param \"HELPER\"))"
    " (subpath \"/usr/lib\") (subpath \"/System/Library\"))"
    "(allow signal process-info-pidinfo (target self))"
    "(allow sysctl-read (sysctl-name-prefix \"hw.\" \"kern.os\" \"vm.malloc\"))"
    "(allow file-read* file-write-data (literal \"/dev/null\"))";

uint64_t cgm_puzzle_now_ms(void) {
    return clock_gettime_nsec_np(CLOCK_MONOTONIC_RAW) / 1000000;
}

static int sibling(char *path) {
    char current[PATH_MAX];
    uint32_t size = sizeof current;
    if (_NSGetExecutablePath(current, &size) || !realpath(current, path)) return 0;
    char *name = strrchr(path, '/');
    if (!name || (size_t)(name - path) + sizeof "/campaign-puzzle" > PATH_MAX) return 0;
    strcpy(name, "/campaign-puzzle");
    struct stat st;
    return !lstat(path, &st) && S_ISREG(st.st_mode) && !(st.st_mode & 022) &&
           (st.st_uid == geteuid() || st.st_uid == 0) && !access(path, X_OK);
}

int cgm_puzzle_launch(int *channel) {
    char helper[PATH_MAX], param[PATH_MAX + 7];
    if (!sibling(helper)) return -1;
    snprintf(param, sizeof param, "HELPER=%s", helper);
    char *argv[] = {"/usr/bin/sandbox-exec", "-D", param, "-p", (char *)profile, helper, NULL};
    char *env[] = {NULL};
    pid_t child = -1;
    int pair[2], one = 1;
    posix_spawnattr_t attr;
    posix_spawn_file_actions_t actions;
    if (socketpair(AF_UNIX, SOCK_STREAM, 0, pair)) return -1;
    if (pair[0] < 3 || pair[1] < 3 || fcntl(pair[0], F_SETFD, FD_CLOEXEC) ||
        setsockopt(pair[0], SOL_SOCKET, SO_NOSIGPIPE, &one, sizeof one) ||
        posix_spawnattr_init(&attr)) goto done;
    if (posix_spawn_file_actions_init(&actions)) goto drop_attr;
    if (posix_spawnattr_setflags(&attr, POSIX_SPAWN_CLOEXEC_DEFAULT | POSIX_SPAWN_SETSID) ||
#if __ENVIRONMENT_MAC_OS_X_VERSION_MIN_REQUIRED__ >= 260000
        posix_spawn_file_actions_addchdir(&actions, "/") ||
#else
        posix_spawn_file_actions_addchdir_np(&actions, "/") ||
#endif
        posix_spawn_file_actions_adddup2(&actions, pair[1], STDIN_FILENO) ||
        posix_spawn_file_actions_adddup2(&actions, pair[1], STDOUT_FILENO) ||
        posix_spawn_file_actions_addopen(&actions, STDERR_FILENO, "/dev/null", O_WRONLY, 0) ||
        posix_spawn(&child, argv[0], &actions, &attr, argv, env)) child = -1;
    posix_spawn_file_actions_destroy(&actions);
drop_attr:
    posix_spawnattr_destroy(&attr);
done:
    close(pair[1]);
    if (child > 0) *channel = pair[0];
    else close(pair[0]);
    return child;
}

// Queue the pinned definition and preset without blocking the owner on startup.
int cgm_puzzle_init(int channel, const uint8_t *data, size_t len) {
    return send(channel, data, len, MSG_DONTWAIT) == (ssize_t)len;
}

// Sample the confined sibling’s resident memory on every
// turn, throughout an outstanding call and on owner ticks. Fail closed if lost.
static int within_budget(pid_t child) {
    struct proc_taskinfo info;
    return child > 0 &&
           proc_pidinfo(child, PROC_PIDTASKINFO, 0, &info, sizeof info) == sizeof info &&
           info.pti_resident_size <= 96ULL * 1024 * 1024;
}

int cgm_puzzle_healthy(int child, int channel) {
    struct pollfd p = {channel, POLLIN, 0};
    return channel >= 0 && within_budget(child) && poll(&p, 1, 0) == 0;
}

int cgm_puzzle_greeting(int child, int channel, uint8_t *out, size_t cap) {
    if (!within_budget(child)) return -1;
    ssize_t n = recv(channel, out, cap, MSG_DONTWAIT);
    if (n < 0 && (errno == EAGAIN || errno == EWOULDBLOCK || errno == EINTR)) return 0;
    return n > 0 ? (int)n : -1;
}

int cgm_puzzle_exchange(int child, int channel, const uint8_t *request, size_t n,
                         uint8_t *reply, size_t cap, uint32_t ms) {
    uint64_t end = clock_gettime_nsec_np(CLOCK_MONOTONIC_RAW) + ms * 1000000ULL;
    if (n && send(channel, request, n, MSG_DONTWAIT) != (ssize_t)n) return -1;
    size_t total = 0;
    while (total < cap && within_budget(child)) {
        uint64_t now = clock_gettime_nsec_np(CLOCK_MONOTONIC_RAW);
        if (now >= end) return -2;
        uint64_t remaining = (end - now + 999999) / 1000000;
        struct pollfd p = {channel, POLLIN, 0};
        int rc = poll(&p, 1, remaining > 25 ? 25 : (int)remaining);
        if (!rc || (rc < 0 && errno == EINTR)) continue;
        if (rc < 0 || p.revents != POLLIN) return -1;
        ssize_t got = recv(channel, reply + total, cap - total, MSG_DONTWAIT);
        if (got <= 0) return -1;
        total += (size_t)got;
        if (clock_gettime_nsec_np(CLOCK_MONOTONIC_RAW) >= end) return -2;
        if (memchr(reply, '\n', total)) return (int)total;
    }
    return -1;
}

static void reap(void *pid) {
    while (waitpid((pid_t)(intptr_t)pid, NULL, 0) < 0 && errno == EINTR) {}
}

void cgm_puzzle_stop(int child, int channel) {
    close(channel);
    if (child <= 0) return;
    // The child cannot fork. Reap just this PID without waiting on the owner queue.
    int rc;
    do { rc = waitpid(child, NULL, WNOHANG); } while (rc < 0 && errno == EINTR);
    if (rc == 0) {
        kill(child, SIGKILL);
        dispatch_async_f(dispatch_get_global_queue(QOS_CLASS_UTILITY, 0), (void *)(intptr_t)child, reap);
    }
}
#else
uint64_t cgm_puzzle_now_ms(void) { return 0; }
int cgm_puzzle_launch(int *channel) { (void)channel; return -1; }
int cgm_puzzle_init(int channel, const uint8_t *data, size_t len) {
    (void)channel; (void)data; (void)len; return 0;
}
int cgm_puzzle_healthy(int child, int channel) { (void)child; (void)channel; return 0; }
int cgm_puzzle_greeting(int child, int channel, uint8_t *out, size_t cap) {
    (void)child; (void)channel; (void)out; (void)cap;
    return -1;
}
int cgm_puzzle_exchange(int child, int channel, const uint8_t *request, size_t n,
                         uint8_t *reply, size_t cap, uint32_t ms) {
    (void)child; (void)channel; (void)request; (void)n; (void)reply; (void)cap; (void)ms;
    return -1;
}
void cgm_puzzle_stop(int child, int channel) { (void)child; (void)channel; }
#endif
