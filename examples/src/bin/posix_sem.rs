//! sem_t declared by the libc crate and driven by cosmo.
//!
//! musl's `sem_t` is 32 bytes and cosmo's is 256. The fork keeps an
//! unnamed semaphore inside the first 32, so the libc crate's declaration
//! is used as it is. The canary behind each semaphore checks that.

use std::cell::UnsafeCell;
use std::mem::size_of;

const CANARY: [u8; 64] = [0xa5; 64];
const THREADS: usize = 4;
const ROUNDS: u64 = 20_000;

#[repr(C)]
struct Guarded {
    sem: UnsafeCell<libc::sem_t>,
    canary: UnsafeCell<[u8; 64]>,
    counter: UnsafeCell<u64>,
}

unsafe impl Sync for Guarded {}

impl Guarded {
    /// Storage with every byte of the semaphore set, the way a stack
    /// slot or a reused allocation would hand it over.
    fn dirty(at: *mut Guarded) {
        unsafe {
            std::ptr::write_bytes(at as *mut u8, 0xff, size_of::<libc::sem_t>());
            (*at).canary = UnsafeCell::new(CANARY);
            (*at).counter = UnsafeCell::new(0);
        }
    }

    fn check(&self, what: &str) {
        let canary = unsafe { *self.canary.get() };
        if canary != CANARY {
            let first = canary.iter().position(|&b| b != 0xa5).unwrap();
            panic!(
                "{what} wrote past the libc crate's {}-byte sem_t (canary byte {first} changed)",
                size_of::<libc::sem_t>()
            );
        }
    }
}

fn errno() -> i32 {
    std::io::Error::last_os_error().raw_os_error().unwrap()
}

fn private() {
    let g: &'static Guarded = unsafe {
        let p = Box::into_raw(Box::<Guarded>::new_uninit()) as *mut Guarded;
        Guarded::dirty(p);
        &*p
    };
    let sem = g.sem.get();
    unsafe {
        assert_eq!(libc::sem_init(sem, 0, 1), 0);
        g.check("sem_init");

        // a binary semaphore as a lock
        std::thread::scope(|s| {
            for _ in 0..THREADS {
                s.spawn(|| {
                    for _ in 0..ROUNDS {
                        assert_eq!(libc::sem_wait(g.sem.get()), 0);
                        *g.counter.get() += 1;
                        assert_eq!(libc::sem_post(g.sem.get()), 0);
                    }
                });
            }
        });
        g.check("sem_wait/sem_post");
        let total = *g.counter.get();
        assert_eq!(total, THREADS as u64 * ROUNDS, "lost increments");

        let mut v = -1;
        assert_eq!(libc::sem_getvalue(sem, &mut v), 0);
        assert_eq!(v, 1);
        assert_eq!(libc::sem_trywait(sem), 0);
        assert_eq!(libc::sem_trywait(sem), -1);
        assert_eq!(errno(), libc::EAGAIN);

        // nothing posts, so this runs into its deadline
        let mut ts: libc::timespec = std::mem::zeroed();
        libc::clock_gettime(libc::CLOCK_REALTIME, &mut ts);
        ts.tv_nsec += 50_000_000;
        if ts.tv_nsec >= 1_000_000_000 {
            ts.tv_sec += 1;
            ts.tv_nsec -= 1_000_000_000;
        }
        assert_eq!(libc::sem_timedwait(sem, &ts), -1);
        assert_eq!(errno(), libc::ETIMEDOUT);

        // a blocked waiter is woken by a post from another thread
        let waiter = std::thread::spawn(move || libc::sem_wait(g.sem.get()));
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert_eq!(libc::sem_post(sem), 0);
        assert_eq!(waiter.join().unwrap(), 0);

        g.check("sem_timedwait");
        assert_eq!(libc::sem_destroy(sem), 0);
        g.check("sem_destroy");
    }
    println!("private: {THREADS} threads x {ROUNDS} rounds, canary intact");
}

fn shared() {
    unsafe {
        let p = libc::mmap(
            std::ptr::null_mut(),
            size_of::<Guarded>(),
            libc::PROT_READ | libc::PROT_WRITE,
            libc::MAP_SHARED | libc::MAP_ANONYMOUS,
            -1,
            0,
        );
        assert_ne!(p, libc::MAP_FAILED);
        let p = p as *mut Guarded;
        Guarded::dirty(p);
        let g = &*p;
        let sem = g.sem.get();
        assert_eq!(libc::sem_init(sem, 1, 0), 0);

        let pid = libc::fork();
        assert!(pid >= 0);
        if pid == 0 {
            libc::usleep(50_000);
            *g.counter.get() = 42;
            libc::sem_post(sem);
            libc::_exit(0);
        }
        // blocks until the child, a different process, posts
        assert_eq!(libc::sem_wait(sem), 0);
        assert_eq!(*g.counter.get(), 42);
        let mut status = 0;
        assert_eq!(libc::waitpid(pid, &mut status, 0), pid);
        assert!(libc::WIFEXITED(status) && libc::WEXITSTATUS(status) == 0);
        g.check("a process-shared semaphore");
        assert_eq!(libc::sem_destroy(sem), 0);
        libc::munmap(p as *mut _, size_of::<Guarded>());
    }
    println!("shared: woken by a post from a forked child, canary intact");
}

fn main() {
    println!("libc::sem_t is {} bytes", size_of::<libc::sem_t>());
    private();
    shared();
    println!("ok");
}
