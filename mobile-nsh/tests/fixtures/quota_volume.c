// Launch the queue test in an isolated mount namespace, including on Android 8.
#define _GNU_SOURCE
#include <sched.h>
#include <stdio.h>
#include <sys/mount.h>
#include <unistd.h>

int main(int argc, char **argv) {
    if (argc < 3) return 2;
    if (unshare(CLONE_NEWNS) || mount(NULL, "/", NULL, MS_REC | MS_PRIVATE, NULL)
        || mount("tmpfs", argv[1], "tmpfs", MS_NODEV | MS_NOSUID, "size=128k")) {
        perror("isolating the quota test volume");
        return 1;
    }
    execv(argv[2], argv + 2);
    perror("starting the queue test");
    return 1;
}
