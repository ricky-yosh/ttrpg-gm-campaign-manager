// Development-only OS checks. Never link these probes into a game or the app.
#define _DARWIN_C_SOURCE
#include <arpa/inet.h>
#include <errno.h>
#include <fcntl.h>
#include <servers/bootstrap.h>
#include <stdlib.h>
#include <sys/resource.h>
#include <sys/socket.h>
#include <sys/un.h>
#include <sys/wait.h>
#include <unistd.h>

static int denied(void) {
    return errno == EPERM || errno == EACCES;
}

static int denied_open(const char *path, int flags) {
    int fd = open(path, flags);
    if (fd < 0) return denied();
    close(fd);
    return 0;
}

static int denied_connect(const struct sockaddr *addr, socklen_t n) {
    int fd = socket(addr->sa_family, SOCK_STREAM, 0);
    if (fd < 0) return denied();
    int result = connect(fd, addr, n) < 0 && denied();
    close(fd);
    return result;
}

int cgm_puzzle_check(void) {
    // Reject accidental launch outside the probe before attempting any fixture access.
    if (!denied_open("/usr/bin/true", O_RDONLY)) return 70;
    const char *port = getenv("CGM_PROBE_PORT");
    if (!port || getenv("CGM_CONTROL") || getenv("HOME") || getenv("PATH")) return 71;
    for (int fd = 3; fd < getdtablesize(); ++fd) {
        if (fcntl(fd, F_GETFD) != -1 || errno != EBADF) return 72;
    }
    if (!denied_open("fixture.campaign/notes", O_RDONLY)) return 73;
    if (!denied_open("profile/state", O_WRONLY)) return 74;
    struct sockaddr_un rpc = {
        .sun_len = sizeof rpc, .sun_family = AF_UNIX, .sun_path = "fixture.rpc"
    };
    if (!denied_connect((struct sockaddr *)&rpc, sizeof rpc)) return 75;
    struct sockaddr_in local = {
        .sin_len = sizeof local, .sin_family = AF_INET,
        .sin_addr.s_addr = htonl(INADDR_LOOPBACK), .sin_port = htons(atoi(port))
    };
    if (!denied_connect((struct sockaddr *)&local, sizeof local)) return 76;
    // Require an explicit denial even if a service isn't installed. Never ask
    // for clipboard contents or try to launch a picker or open a URL.
    const name_t services[] = {
        "com.apple.pasteboard.1", "com.apple.appkit.xpc.openAndSavePanelService",
        "com.apple.coreservices.launchservicesd",
    };
    for (size_t i = 0; i < sizeof services / sizeof services[0]; ++i) {
        mach_port_t service;
        if (bootstrap_look_up(bootstrap_port, services[i], &service) != BOOTSTRAP_NOT_PRIVILEGED)
            return 80;
    }
    // Only the initial helper path has an exec exception. Protect the dedicated
    // channel from re-exec as well as other inherited descriptors.
    for (int fd = 0; fd < 3; ++fd) {
        if (fcntl(fd, F_SETFD, FD_CLOEXEC) < 0) return 79;
    }
    execl("/usr/bin/true", "true", (char *)NULL);
    if (!denied()) return 79;
    pid_t child = fork();
    if (child == 0) _exit(0);
    if (child > 0) {
        waitpid(child, NULL, 0);
        return 77;
    }
    if (!denied()) return 77;
    struct rlimit none = {0, 0}, cpu = {2, 2};
    if (setrlimit(RLIMIT_CORE, &none) || setrlimit(RLIMIT_FSIZE, &none) ||
        setrlimit(RLIMIT_CPU, &cpu)) return 78;
    return 0;
}
