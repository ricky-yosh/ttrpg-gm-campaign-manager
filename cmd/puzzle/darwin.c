#define _DARWIN_C_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <libproc.h>
#include <signal.h>
#include <stdlib.h>
#include <string.h>
#include <sys/resource.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/un.h>
#include <unistd.h>

// The only inputs are the dedicated socket pair and the embedded script.
// Refuse accidental direct invocation or a launcher missing the sandbox.
int cgm_lantern_restrict(void) {
    int fd = open("/usr/bin/true", O_RDONLY);
    if (fd >= 0) {
        close(fd);
        return 0;
    }
    if (errno != EACCES && errno != EPERM) return 0;
    const char *jit = getenv("JSC_useJIT");
    if (!jit || strcmp(jit, "false") || getenv("HOME") || getenv("PATH")) return 0;
    for (int i = 0; i < 3; ++i) {
        struct stat st;
        if (fstat(i, &st) || fcntl(i, F_SETFD, FD_CLOEXEC)) return 0;
        if (i == 2) {
            if (!S_ISCHR(st.st_mode)) return 0;
        } else {
            pid_t peer = 0;
            socklen_t size = sizeof peer;
            if (!S_ISSOCK(st.st_mode) ||
                getsockopt(i, SOL_LOCAL, LOCAL_PEERPID, &peer, &size) ||
                peer <= 1 || peer != getppid()) return 0;
        }
    }
    // The three validated descriptors must be the complete list. Reserve an
    // extra slot to detect overflow without walking the inherited open limit.
    struct proc_fdinfo fds[4];
    if (proc_pidinfo(getpid(), PROC_PIDLISTFDS, 0, fds, sizeof fds) != 3 * sizeof fds[0]) return 0;
    for (int i = 0; i < 3; ++i) if (fds[i].proc_fd < 0 || fds[i].proc_fd > 2) return 0;
    struct rlimit none = {0, 0}, cpu = {4, 4};
    if (setrlimit(RLIMIT_CORE, &none) || setrlimit(RLIMIT_FSIZE, &none) ||
        setrlimit(RLIMIT_CPU, &cpu) || signal(SIGALRM, SIG_DFL) == SIG_ERR) return 0;
    sigset_t alarm_set;
    sigemptyset(&alarm_set);
    sigaddset(&alarm_set, SIGALRM);
    if (sigprocmask(SIG_UNBLOCK, &alarm_set, NULL)) return 0;
    alarm(30 * 60);
    return 1;
}

int cgm_lantern_memory(void) {
    struct rusage usage;
    return !getrusage(RUSAGE_SELF, &usage) && usage.ru_maxrss <= 96L * 1024 * 1024;
}
