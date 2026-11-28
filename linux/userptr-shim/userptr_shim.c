/*
 * victory userptr shim: lets RADV import file-backed host memory.
 *
 * Under Wine every section (CreateFileMapping) is a shared mapping of a
 * file (wineserver's anonymous mapping file). vkd3d-proton opens title
 * memory as a GPU heap with VK_EXT_external_memory_host, which RADV turns
 * into an amdgpu userptr through libdrm's amdgpu_create_bo_from_user_mem.
 * libdrm always asks for AMDGPU_GEM_USERPTR_ANONONLY, and the kernel then
 * refuses any range backed by a file. vkd3d-proton falls back to a fresh
 * allocation of its own and reports success: the GPU reads other memory.
 *
 * This shim, loaded with LD_PRELOAD, drops ANONONLY from the userptr
 * request and nothing else. The kernel's HMM path then pins the shared
 * pages themselves, so the GPU sees the bytes every view of the section
 * shows.
 *
 * Caveat: a userptr BO follows the virtual range it was made on. The range
 * must stay mapped for as long as the heap is used (vkd3d-proton's
 * OpenExistingHeapFromFileMapping unmaps its view at once: do not use it).
 *
 * VICTORY_UDMABUF=1 (off by default; needs linux/wine/0002-*.patch, which
 * seals Wine's section memfds against shrinking, and /dev/udmabuf in the
 * sandbox): a registered userptr over one stretch of one Wine section
 * becomes a dma-buf of the section's own pages instead (udmabuf), imported
 * as an ordinary GEM object. A userptr is walked page by page by amdgpu at
 * every submission and invalidated by every protection change in its range
 * (write watching, guards); the dma-buf is pinned once and is neither. The
 * memfds are learned at mmap() (Wine maps every section view through it):
 * one dup per section of 16 MB or more, kept for the run (such a section
 * stays allocated after Wine frees it; the title keeps its pools).
 * Anything else falls back to the userptr.
 *
 * Build: cc -O2 -shared -fPIC -o libvictory_userptr.so userptr_shim.c -ldl
 */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <unistd.h>

#define DRM_AMDGPU_GEM_USERPTR 0x11
#define AMDGPU_GEM_USERPTR_ANONONLY (1u << 1)
#define AMDGPU_GEM_USERPTR_REGISTER (1u << 3)

/* include/uapi/drm/amdgpu_drm.h */
struct drm_amdgpu_gem_userptr {
    uint64_t addr;
    uint64_t size;
    uint32_t flags;
    uint32_t handle;
};

typedef int (*command_write_read)(int, unsigned long, void *, unsigned long);

static int verbose(void)
{
    static int level = -1;
    if (level < 0) {
        const char *v = getenv("VICTORY_USERPTR_SHIM_LOG");
        level = v && *v && strcmp(v, "0") != 0;
    }
    return level;
}

/* The real drmCommandWriteRead. libdrm comes in with the Vulkan driver,
 * which the loader opens RTLD_LOCAL: RTLD_NEXT does not see it, so it is
 * looked up in libdrm.so.2 itself (already loaded by the caller). */
static command_write_read real(void)
{
    static command_write_read next;
    if (next)
        return next;
    next = (command_write_read)dlsym(RTLD_NEXT, "drmCommandWriteRead");
    if (!next) {
        void *libdrm = dlopen("libdrm.so.2", RTLD_NOW | RTLD_NOLOAD);
        if (!libdrm)
            libdrm = dlopen("libdrm.so.2", RTLD_NOW | RTLD_LOCAL);
        if (libdrm)
            next = (command_write_read)dlsym(libdrm, "drmCommandWriteRead");
    }
    if (!next)
        fprintf(stderr, "victory userptr shim: no drmCommandWriteRead: %s\n", dlerror());
    return next;
}

/* ---- Wine's section memfds, learned at mmap() ---- */

#define SECTIONS_MAX 16384
struct section { dev_t dev; ino_t ino; int fd; };
static struct section sections[SECTIONS_MAX];
static int section_count;
static atomic_flag sections_lock = ATOMIC_FLAG_INIT;

static void lock_sections(void) { while (atomic_flag_test_and_set_explicit(&sections_lock, memory_order_acquire)) ; }
static void unlock_sections(void) { atomic_flag_clear_explicit(&sections_lock, memory_order_release); }

static int udmabuf_on(void)
{
    static int on = -1;
    if (on < 0) {
        const char *v = getenv("VICTORY_UDMABUF");
        on = v && strcmp(v, "1") == 0;
    }
    return on;
}

/* Whether `fd` is one of Wine's section memfds (no allocation: called from mmap). */
static int is_wine_section(int fd)
{
    char path[64], target[64];
    snprintf(path, sizeof path, "/proc/self/fd/%d", fd);
    ssize_t n = readlink(path, target, sizeof target - 1);
    if (n <= 0)
        return 0;
    target[n] = 0;
    return strncmp(target, "/memfd:wine-mapping", 19) == 0;
}

/* Sections this big or more are kept (the title's pools, renderer port 1's
 * 185 MB graphics heap); small ones come and go and would stay allocated. */
#define SECTION_MIN (16u << 20)

static void note_section(int fd)
{
    struct stat st;
    if (fstat(fd, &st) != 0 || st.st_size < SECTION_MIN || !is_wine_section(fd))
        return;
    lock_sections();
    for (int i = 0; i < section_count; i++)
        if (sections[i].ino == st.st_ino && sections[i].dev == st.st_dev) {
            unlock_sections();
            return;
        }
    if (section_count < SECTIONS_MAX) {
        int copy = fcntl(fd, F_DUPFD_CLOEXEC, 3);
        if (copy >= 0)
            sections[section_count++] = (struct section){ st.st_dev, st.st_ino, copy };
    }
    unlock_sections();
}

static int section_fd(unsigned long ino)
{
    int fd = -1;
    lock_sections();
    for (int i = 0; i < section_count; i++)
        if (sections[i].ino == ino) { fd = sections[i].fd; break; }
    unlock_sections();
    return fd;
}

typedef void *(*mmap_fn)(void *, size_t, int, int, int, off_t);

void *mmap(void *addr, size_t length, int prot, int flags, int fd, off_t offset)
{
    static mmap_fn next;
    if (!next)
        next = (mmap_fn)dlsym(RTLD_NEXT, "mmap");
    void *r = next(addr, length, prot, flags, fd, offset);
    if (r != MAP_FAILED && fd >= 0 && (flags & MAP_SHARED) && udmabuf_on())
        note_section(fd);
    return r;
}

void *mmap64(void *addr, size_t length, int prot, int flags, int fd, off_t offset)
{
    return mmap(addr, length, prot, flags, fd, offset);
}

/* ---- the userptr turned into a udmabuf ---- */

/* udmabuf uapi (include/uapi/linux/udmabuf.h) */
struct udmabuf_create { uint32_t memfd; uint32_t flags; uint64_t offset; uint64_t size; };
#define UDMABUF_FLAGS_CLOEXEC 0x01
#define UDMABUF_CREATE _IOW('u', 0x42, struct udmabuf_create)
/* drm uapi */
struct drm_prime_handle { uint32_t handle; uint32_t flags; int32_t fd; };
#define DRM_IOCTL_PRIME_FD_TO_HANDLE _IOWR('d', 0x2e, struct drm_prime_handle)

/* The section inode and file offset of [addr, addr+size) if it is one
 * stretch of one section (contiguous offsets), from /proc/self/maps. */
static int find_stretch(uint64_t addr, uint64_t size, unsigned long *ino_out, uint64_t *off_out)
{
    FILE *f = fopen("/proc/self/maps", "re");
    if (!f)
        return 0;
    char line[512];
    uint64_t want = addr, end = addr + size;
    unsigned long ino = 0;
    uint64_t first_off = 0;
    int ok = 0, started = 0;
    while (fgets(line, sizeof line, f)) {
        unsigned long long a, b, off;
        unsigned long inode;
        char perms[8];
        int path_at = 0;
        if (sscanf(line, "%llx-%llx %7s %llx %*s %lu %n", &a, &b, perms, &off, &inode, &path_at) < 5)
            continue;
        if (b <= want || a >= end)
            continue;
        if (a > want || perms[3] != 's' || !strstr(line + path_at, "/memfd:wine-mapping"))
            break; /* a hole, a private mapping or another file */
        uint64_t here = off + (want - a);
        if (!started) {
            ino = inode;
            first_off = here;
            started = 1;
        } else if (inode != ino || here != first_off + (want - addr)) {
            break;
        }
        want = b < end ? b : end;
        if (want >= end) { ok = 1; break; }
    }
    fclose(f);
    if (ok) { *ino_out = ino; *off_out = first_off; }
    return ok;
}

/* A GEM handle of a dma-buf of the section's pages under [addr, addr+size),
 * or 0. */
static uint32_t udmabuf_handle(int drm_fd, uint64_t addr, uint64_t size)
{
    static int dev = -2;
    unsigned long ino;
    uint64_t off;
    if (!find_stretch(addr, size, &ino, &off))
        return 0;
    int memfd = section_fd(ino);
    if (memfd < 0)
        return 0;
    if (dev == -2)
        dev = open("/dev/udmabuf", O_RDWR | O_CLOEXEC);
    if (dev < 0)
        return 0;
    struct udmabuf_create c = { (uint32_t)memfd, UDMABUF_FLAGS_CLOEXEC, off, size };
    int buf = ioctl(dev, UDMABUF_CREATE, &c);
    if (buf < 0) {
        if (verbose())
            fprintf(stderr, "victory userptr shim: udmabuf of %#lx+%#lx (section %lu at %#lx) refused: %s\n",
                    (unsigned long)addr, (unsigned long)size, ino, (unsigned long)off, strerror(errno));
        return 0;
    }
    struct drm_prime_handle h = { 0, 0, buf };
    int r = ioctl(drm_fd, DRM_IOCTL_PRIME_FD_TO_HANDLE, &h);
    close(buf);
    return r == 0 ? h.handle : 0;
}

static atomic_ulong udmabuf_made, udmabuf_bytes, userptr_kept;

int drmCommandWriteRead(int fd, unsigned long index, void *data, unsigned long size)
{
    command_write_read next = real();
    if (!next)
        return -1;
    if (index == DRM_AMDGPU_GEM_USERPTR && size == sizeof(struct drm_amdgpu_gem_userptr) && data) {
        struct drm_amdgpu_gem_userptr *args = data;
        /* Only RADV's host imports (registered userptrs) are touched. */
        if ((args->flags & AMDGPU_GEM_USERPTR_REGISTER) && udmabuf_on()) {
            uint32_t handle = udmabuf_handle(fd, args->addr, args->size);
            if (handle) {
                args->handle = handle;
                unsigned long n = atomic_fetch_add(&udmabuf_made, 1) + 1;
                unsigned long mb = (atomic_fetch_add(&udmabuf_bytes, args->size) + args->size) >> 20;
                if (verbose() || n <= 4 || (n & (n - 1)) == 0)
                    fprintf(stderr, "victory userptr shim: udmabuf %#lx+%#lx -> handle %u (%lu so far, %lu MB; %lu userptrs)\n",
                            (unsigned long)args->addr, (unsigned long)args->size, handle, n, mb,
                            (unsigned long)atomic_load(&userptr_kept));
                return 0;
            }
            atomic_fetch_add(&userptr_kept, 1);
        }
        if ((args->flags & AMDGPU_GEM_USERPTR_REGISTER) && (args->flags & AMDGPU_GEM_USERPTR_ANONONLY)) {
            args->flags &= ~AMDGPU_GEM_USERPTR_ANONONLY;
            int r = next(fd, index, data, size);
            if (verbose())
                fprintf(stderr, "victory userptr shim: %#lx+%#lx -> %d\n",
                        (unsigned long)args->addr, (unsigned long)args->size, r);
            return r;
        }
    }
    return next(fd, index, data, size);
}
