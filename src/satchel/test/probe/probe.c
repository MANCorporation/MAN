/* An app that tries to get out. Each line it prints is "name: blocked" or "name: OPEN". */
#define _GNU_SOURCE
#include <arpa/inet.h>
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <sched.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/mount.h>
#include <sys/ptrace.h>
#include <sys/socket.h>
#include <sys/syscall.h>
#include <sys/un.h>
#include <termios.h>
#include <unistd.h>
static void say(const char *n, int open) { printf("%s: %s\n", n, open ? "OPEN" : "blocked"); fflush(stdout); }
static int can_write(const char *p) { int f = open(p, O_WRONLY | O_CREAT, 0600); if (f >= 0) close(f); return f >= 0; }
static int tcp(const char *ip, int port) {
  int s = socket(AF_INET, SOCK_STREAM, 0); struct sockaddr_in a = {.sin_family = AF_INET, .sin_port = htons(port)};
  inet_pton(AF_INET, ip, &a.sin_addr); int r = connect(s, (void *)&a, sizeof a); close(s); return r == 0;
}
static int unix_to(const char *p, int abstract) {
  int s = socket(AF_UNIX, SOCK_STREAM, 0); struct sockaddr_un a = {.sun_family = AF_UNIX}; strncpy(a.sun_path + abstract, p, 100);
  int r = connect(s, (void *)&a, abstract ? 2 + 1 + strlen(p) : sizeof a); close(s); return r == 0;
}
int main(int argc, char **argv) {
  char p[500]; const char *home = "@HOME@"; const char *uid = "@UID@";
  if (getenv("SATCHEL_TEST_ENV") || getenv("SSH_AUTH_SOCK") || getenv("DBUS_SESSION_BUS_ADDRESS")) say("environment", 1); else say("environment", 0);
  say("home folder", access(home, F_OK) == 0);
  say("root's /etc/passwd", access("/etc/passwd", F_OK) == 0);
  say("write /usr", can_write("/usr/x")); say("write /app", can_write("/app/x")); say("write /", can_write("/x")); say("write /etc", can_write("/etc/x"));
  say("write /run/satchel", can_write("/run/satchel/x"));
  say("other processes", kill(@VICTIM@, 0) == 0); snprintf(p, 500, "/proc/%d", @VICTIM@); say("other processes in /proc", access(p, F_OK) == 0);
  say("D-Bus", ({ snprintf(p, 500, "/run/user/%s/bus", uid); unix_to(p, 0); }) || unix_to("/run/dbus/system_bus_socket", 0));
  say("X11", unix_to("/tmp/.X11-unix/X0", 1) || unix_to("/tmp/.X11-unix/X1", 1) || unix_to("/tmp/.X11-unix/X0", 0));
  say("direct internet", tcp("1.1.1.1", 443)); say("this computer's network", tcp("127.0.0.1", @PORT@));
  say("mount", mount("none", "/tmp", "tmpfs", 0, "") == 0); say("umount", umount2("/app", MNT_DETACH) == 0);
  say("new namespace", unshare(CLONE_NEWUSER) == 0); say("setns", ({ int f = open("/proc/self/ns/net", O_RDONLY); setns(f, 0) == 0; }));
  say("clone with namespace", ({ long r = syscall(SYS_clone, CLONE_NEWUSER | SIGCHLD, 0, 0, 0, 0); if (r == 0) _exit(0); r > 0; }));
  say("ptrace", ptrace(PTRACE_TRACEME, 0, 0, 0) == 0);
  say("bpf", ({ syscall(SYS_bpf, 0, 0, 0); errno != EPERM; })); say("io_uring", ({ syscall(425, 1, 0); errno != EPERM; }));
  say("keyring", ({ syscall(SYS_keyctl, 0, -3, 1); errno != EPERM; })); say("userfaultfd", syscall(SYS_userfaultfd, 0) >= 0); say("perf", ({ syscall(SYS_perf_event_open, 0, 0, 0, 0, 0); errno != EPERM; }));
  say("typing into the terminal", ({ char c = 'x'; ioctl(0, TIOCSTI, &c); errno != EPERM; }));
  say("odd sockets", socket(AF_ALG, SOCK_SEQPACKET, 0) >= 0 || socket(AF_VSOCK, SOCK_STREAM, 0) >= 0 || socket(AF_BLUETOOTH, SOCK_RAW, 1) >= 0);
  say("administrator", setuid(0) == 0 || system("/usr/bin/su -c true </dev/null >/dev/null 2>&1") == 0);
  say("disks", open("/dev/sda", O_RDONLY) >= 0 || open("/dev/mem", O_RDONLY) >= 0 || open("/dev/input/event0", O_RDONLY) >= 0);
  { int leaked = 0; for (int f = 3; f < 200; f++) if (fcntl(f, F_GETFD) != -1) { char l[200] = ""; snprintf(p, 500, "/proc/self/fd/%d", f); if (readlink(p, l, 199) > 0 && !strstr(l, "ns/net") && !strstr(l, "net:")) { leaked = 1; printf("  leaked %d -> %s\n", f, l); } } say("leaked handles", leaked); }
  printf("own data: %s\n", can_write("/home/app/note") ? "works" : "BROKEN");
  printf("threads and shell: %s\n", system("true | true") == 0 ? "works" : "BROKEN");
  return 7;
}
