// Compile-time asserts that cosmo's struct layouts match musl's, the C half of struct_layout_check.rs.

#include <dirent.h>
#include <fcntl.h>
#include <stddef.h>
#include <sys/stat.h>
#include <time.h>
#include <ucontext.h>

#define CHECK(strct, field, off) \
    _Static_assert(offsetof(struct strct, field) == (off), \
                   #strct "." #field " moved; fix the shim's layout contract")

CHECK(timespec, tv_sec, 0);
CHECK(timespec, tv_nsec, 8);
_Static_assert(sizeof(struct timespec) == 16, "timespec size");

// musl's struct stat differs by architecture and the fork follows it. What
// only other systems report (birth time, flags, generation) sits where
// musl has padding, so the sizes have to match exactly.
CHECK(stat, st_dev, 0);
CHECK(stat, st_ino, 8);
#ifdef __x86_64__
CHECK(stat, st_nlink, 16);
CHECK(stat, st_mode, 24);
CHECK(stat, st_uid, 28);
CHECK(stat, st_gid, 32);
CHECK(stat, st_rdev, 40);
_Static_assert(sizeof(struct stat) == 144, "cosmo stat size");
#elif defined(__aarch64__)
CHECK(stat, st_mode, 16);
CHECK(stat, st_nlink, 20);
CHECK(stat, st_uid, 24);
CHECK(stat, st_gid, 28);
CHECK(stat, st_rdev, 32);
CHECK(stat, st_birthtime, 40);
CHECK(stat, st_birthtimensec, 60);
CHECK(stat, st_flags, 120);
CHECK(stat, st_gen, 124);
_Static_assert(sizeof(struct stat) == 128, "cosmo stat size");
#endif
CHECK(stat, st_size, 48);
CHECK(stat, st_blksize, 56);
CHECK(stat, st_blocks, 64);
CHECK(stat, st_atim, 72);
CHECK(stat, st_mtim, 88);
CHECK(stat, st_ctim, 104);

CHECK(dirent, d_ino, 0);
CHECK(dirent, d_off, 8);
CHECK(dirent, d_reclen, 16);
CHECK(dirent, d_type, 18);
CHECK(dirent, d_name, 19);
_Static_assert(sizeof(struct dirent) == 280, "dirent size");

CHECK(flock, l_type, 0);
CHECK(flock, l_whence, 2);
CHECK(flock, l_start, 8);
CHECK(flock, l_len, 16);
CHECK(flock, l_pid, 24);
// musl's flock is 32 bytes (4 of tail padding); cosmo's l_sysid at 28 fits
// inside. Anything bigger would let cosmo write past a musl-sized struct.
_Static_assert(sizeof(struct flock) <= 32, "cosmo flock outgrew musl's 32 bytes");

#include <sys/utsname.h>
CHECK(utsname, sysname, 0);
CHECK(utsname, nodename, 65);
CHECK(utsname, release, 130);
CHECK(utsname, version, 195);
CHECK(utsname, machine, 260);
CHECK(utsname, domainname, 325);
_Static_assert(sizeof(struct utsname) == 390, "cosmo utsname size");

// sigset_t is 8 bytes against musl's 128, which is fine as long as
// it only crosses by pointer. Inside struct sigaction the fork pads it.
#include <signal.h>
CHECK(sigaction, sa_handler, 0);
CHECK(sigaction, sa_mask, 8);
CHECK(sigaction, sa_flags, 136);
CHECK(sigaction, sa_restorer, 144);
_Static_assert(sizeof(struct sigaction) == 152, "cosmo sigaction size");

#include <sys/statfs.h>
#include <sys/statvfs.h>
CHECK(statfs, f_type, 0);
CHECK(statfs, f_bsize, 8);
CHECK(statfs, f_blocks, 16);
CHECK(statfs, f_bfree, 24);
CHECK(statfs, f_bavail, 32);
CHECK(statfs, f_files, 40);
CHECK(statfs, f_ffree, 48);
CHECK(statfs, f_fsid, 56);
CHECK(statfs, f_namelen, 64);
CHECK(statfs, f_frsize, 72);
CHECK(statfs, f_flags, 80);
CHECK(statfs, f_spare, 88);
_Static_assert(sizeof(struct statfs) == 120, "cosmo statfs size");
// The other direction: cosmo's statvfs is smaller than musl's 112, so it
// short-writes and needs no widening. Pinned so that stops being quiet if
// a cosmocc upgrade grows it.
_Static_assert(sizeof(struct statvfs) <= 112,
               "cosmo statvfs outgrew musl's 112 bytes");

#include <pthread.h>
_Static_assert(sizeof(pthread_attr_t) == 56, "cosmo pthread_attr_t size");

_Static_assert(sizeof(pthread_mutex_t) == 40, "cosmo pthread_mutex_t size");
_Static_assert(_Alignof(pthread_mutex_t) == 8, "cosmo pthread_mutex_t alignment");

// 256 bytes against musl's 32. The fork's sem_init() and friends stay
// inside the first 32 for an unnamed semaphore, and a named one is
// allocated by sem_open().
#include <semaphore.h>
_Static_assert(sizeof(sem_t) == 256, "cosmo sem_t size");
_Static_assert(_Alignof(sem_t) == 8, "cosmo sem_t alignment");

#include <termios.h>
CHECK(termios, c_iflag, 0);
CHECK(termios, c_oflag, 4);
CHECK(termios, c_cflag, 8);
CHECK(termios, c_lflag, 12);
CHECK(termios, c_line, 16);
CHECK(termios, c_cc, 17);
CHECK(termios, _c_ispeed, 52);
CHECK(termios, _c_ospeed, 56);
_Static_assert(NCCS == 32, "cosmo NCCS");
_Static_assert(sizeof(struct termios) == 60, "cosmo termios size");

CHECK(ucontext, uc_flags, 0);
CHECK(ucontext, uc_link, 8);
CHECK(ucontext, uc_stack, 16);
#ifdef __x86_64__
CHECK(ucontext, uc_mcontext, 40);
CHECK(ucontext, uc_sigmask, 296);
_Static_assert(sizeof(mcontext_t) == 256, "mcontext size");
CHECK(sigcontext, rip, 168 - 40); // kernel sigcontext order, gregs[16]
CHECK(sigcontext, rsp, 160 - 40); // gregs[15]
CHECK(sigcontext, fpregs, 184);
#elif defined(__aarch64__)
CHECK(ucontext, uc_sigmask, 40);
CHECK(ucontext, uc_mcontext, 176); // musl: 40 + 128B sigset, align 16
CHECK(sigcontext, fault_address, 0);
CHECK(sigcontext, sp, 256);
CHECK(sigcontext, pc, 264);
CHECK(sigcontext, pstate, 272);
#endif
