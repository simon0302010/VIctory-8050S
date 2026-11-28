/*
 * Checks, natively and without the game, what step 5 of the 2026-11-28
 * performance plan builds on: memory shaped like Wine's sections (a sealed
 * memfd, mapped shared) handed to RADV as a dma-buf through /dev/udmabuf.
 *
 * 1. coherence: the CPU writes the mapping, the GPU copies it out at once
 *    (no flush): equal? The GPU writes into it, the CPU reads: equal?
 * 2. cost per submission with that memory alive, against the same memory
 *    imported as host memory (a userptr: amdgpu walks it at every
 *    submission). Run the userptr half under the shim (it lifts libdrm's
 *    ANONONLY): LD_PRELOAD=.../libvictory_userptr.so.
 *
 * Build: cc -O2 -o udmabuf_check udmabuf_check.c -lvulkan
 * Usage: udmabuf_check [MiB, default 1024]
 */
#define _GNU_SOURCE
#include <fcntl.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <time.h>
#include <unistd.h>
#include <vulkan/vulkan.h>

struct udmabuf_create { uint32_t memfd; uint32_t flags; uint64_t offset; uint64_t size; };
#define UDMABUF_CREATE _IOW('u', 0x42, struct udmabuf_create)

#define CHECK(x) do { VkResult r_ = (x); if (r_ != VK_SUCCESS) { fprintf(stderr, "%s: %d\n", #x, r_); exit(1); } } while (0)

static VkDevice dev;
static VkQueue queue;
static VkCommandPool pool;
static VkPhysicalDeviceMemoryProperties mem_props;

static double now_ms(void)
{
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return t.tv_sec * 1e3 + t.tv_nsec / 1e6;
}

static uint32_t pick_type(uint32_t bits, VkMemoryPropertyFlags want)
{
    for (uint32_t i = 0; i < mem_props.memoryTypeCount; i++)
        if ((bits & (1u << i)) && (mem_props.memoryTypes[i].propertyFlags & want) == want)
            return i;
    fprintf(stderr, "no memory type for bits %#x want %#x\n", bits, want);
    exit(1);
}

static VkBuffer make_buffer(VkDeviceSize size, VkExternalMemoryHandleTypeFlags ext)
{
    VkExternalMemoryBufferCreateInfo e = { VK_STRUCTURE_TYPE_EXTERNAL_MEMORY_BUFFER_CREATE_INFO, NULL, ext };
    VkBufferCreateInfo ci = { VK_STRUCTURE_TYPE_BUFFER_CREATE_INFO, ext ? &e : NULL, 0, size,
                              VK_BUFFER_USAGE_TRANSFER_SRC_BIT | VK_BUFFER_USAGE_TRANSFER_DST_BIT |
                                  VK_BUFFER_USAGE_SHADER_DEVICE_ADDRESS_BIT,
                              VK_SHARING_MODE_EXCLUSIVE, 0, NULL };
    VkBuffer b;
    CHECK(vkCreateBuffer(dev, &ci, NULL, &b));
    return b;
}

static void copy_and_wait(VkBuffer from, VkBuffer to, VkDeviceSize size)
{
    VkCommandBufferAllocateInfo ai = { VK_STRUCTURE_TYPE_COMMAND_BUFFER_ALLOCATE_INFO, NULL, pool, VK_COMMAND_BUFFER_LEVEL_PRIMARY, 1 };
    VkCommandBuffer cb;
    CHECK(vkAllocateCommandBuffers(dev, &ai, &cb));
    VkCommandBufferBeginInfo bi = { VK_STRUCTURE_TYPE_COMMAND_BUFFER_BEGIN_INFO, NULL, VK_COMMAND_BUFFER_USAGE_ONE_TIME_SUBMIT_BIT, NULL };
    CHECK(vkBeginCommandBuffer(cb, &bi));
    if (size) {
        VkBufferCopy r = { 0, 0, size };
        vkCmdCopyBuffer(cb, from, to, 1, &r);
    }
    /* What the GPU wrote is made visible to the host. */
    VkMemoryBarrier mb = { VK_STRUCTURE_TYPE_MEMORY_BARRIER, NULL, VK_ACCESS_TRANSFER_WRITE_BIT, VK_ACCESS_HOST_READ_BIT };
    vkCmdPipelineBarrier(cb, VK_PIPELINE_STAGE_TRANSFER_BIT, VK_PIPELINE_STAGE_HOST_BIT, 0, 1, &mb, 0, NULL, 0, NULL);
    CHECK(vkEndCommandBuffer(cb));
    VkSubmitInfo si = { VK_STRUCTURE_TYPE_SUBMIT_INFO, NULL, 0, NULL, NULL, 1, &cb, 0, NULL };
    CHECK(vkQueueSubmit(queue, 1, &si, VK_NULL_HANDLE));
    CHECK(vkQueueWaitIdle(queue));
    vkFreeCommandBuffers(dev, pool, 1, &cb);
}

/* Mean ms of `n` empty submissions with their wait. */
static double submit_cost(int n)
{
    copy_and_wait(VK_NULL_HANDLE, VK_NULL_HANDLE, 0);
    double t = now_ms();
    for (int i = 0; i < n; i++)
        copy_and_wait(VK_NULL_HANDLE, VK_NULL_HANDLE, 0);
    return (now_ms() - t) / n;
}

int main(int argc, char **argv)
{
    size_t mib = argc > 1 ? strtoul(argv[1], NULL, 10) : 1024;
    VkDeviceSize size = (VkDeviceSize)mib << 20;
    const char *mode = getenv("CHECK_MODE"); /* "udmabuf" (default) or "userptr" */
    int userptr = mode && strcmp(mode, "userptr") == 0;

    VkApplicationInfo app = { VK_STRUCTURE_TYPE_APPLICATION_INFO, NULL, "udmabuf_check", 1, NULL, 0, VK_API_VERSION_1_2 };
    VkInstanceCreateInfo ici = { VK_STRUCTURE_TYPE_INSTANCE_CREATE_INFO, NULL, 0, &app, 0, NULL, 0, NULL };
    VkInstance inst;
    CHECK(vkCreateInstance(&ici, NULL, &inst));
    uint32_t n = 1;
    VkPhysicalDevice phys;
    vkEnumeratePhysicalDevices(inst, &n, &phys);
    vkGetPhysicalDeviceMemoryProperties(phys, &mem_props);
    float prio = 1;
    VkDeviceQueueCreateInfo qci = { VK_STRUCTURE_TYPE_DEVICE_QUEUE_CREATE_INFO, NULL, 0, 0, 1, &prio };
    const char *exts[] = { "VK_KHR_external_memory_fd", "VK_EXT_external_memory_dma_buf", "VK_EXT_external_memory_host" };
    /* Device addresses on, as vkd3d-proton has them: RADV then puts every
     * allocation into every submission (its global BO list). */
    VkPhysicalDeviceVulkan12Features f12 = { VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VULKAN_1_2_FEATURES };
    f12.bufferDeviceAddress = VK_TRUE;
    VkDeviceCreateInfo dci = { VK_STRUCTURE_TYPE_DEVICE_CREATE_INFO, &f12, 0, 1, &qci, 0, NULL, 3, exts, NULL };
    CHECK(vkCreateDevice(phys, &dci, NULL, &dev));
    vkGetDeviceQueue(dev, 0, 0, &queue);
    VkCommandPoolCreateInfo pci = { VK_STRUCTURE_TYPE_COMMAND_POOL_CREATE_INFO, NULL, 0, 0 };
    CHECK(vkCreateCommandPool(dev, &pci, NULL, &pool));

    double alone = submit_cost(200);

    /* Memory as Wine makes a section: a sealed memfd, mapped shared. */
    int m = memfd_create("wine-mapping", MFD_ALLOW_SEALING);
    if (ftruncate(m, size) || fcntl(m, F_ADD_SEALS, F_SEAL_SHRINK | F_SEAL_SEAL)) { perror("memfd"); return 1; }
    uint32_t *p = mmap(NULL, size, PROT_READ | PROT_WRITE, MAP_SHARED, m, 0);
    memset(p, 0, size);

    VkExternalMemoryHandleTypeFlagBits kind = userptr ? VK_EXTERNAL_MEMORY_HANDLE_TYPE_HOST_ALLOCATION_BIT_EXT
                                                      : VK_EXTERNAL_MEMORY_HANDLE_TYPE_DMA_BUF_BIT_EXT;
    VkBuffer shared = make_buffer(size, kind);
    VkMemoryRequirements req;
    vkGetBufferMemoryRequirements(dev, shared, &req);
    VkDeviceMemory shared_mem;
    VkMemoryAllocateFlagsInfo flags = { VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_FLAGS_INFO, NULL, VK_MEMORY_ALLOCATE_DEVICE_ADDRESS_BIT, 0 };
    if (userptr) {
        PFN_vkGetMemoryHostPointerPropertiesEXT get = (void *)vkGetDeviceProcAddr(dev, "vkGetMemoryHostPointerPropertiesEXT");
        VkMemoryHostPointerPropertiesEXT hp = { VK_STRUCTURE_TYPE_MEMORY_HOST_POINTER_PROPERTIES_EXT };
        CHECK(get(dev, kind, p, &hp));
        VkImportMemoryHostPointerInfoEXT imp = { VK_STRUCTURE_TYPE_IMPORT_MEMORY_HOST_POINTER_INFO_EXT, &flags, kind, p };
        VkMemoryAllocateInfo mai = { VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO, &imp, size, pick_type(hp.memoryTypeBits & req.memoryTypeBits, 0) };
        CHECK(vkAllocateMemory(dev, &mai, NULL, &shared_mem));
    } else {
        int u = open("/dev/udmabuf", O_RDWR | O_CLOEXEC);
        struct udmabuf_create c = { (uint32_t)m, 1, 0, size };
        int buf = ioctl(u, UDMABUF_CREATE, &c);
        if (buf < 0) { perror("udmabuf"); return 1; }
        PFN_vkGetMemoryFdPropertiesKHR get = (void *)vkGetDeviceProcAddr(dev, "vkGetMemoryFdPropertiesKHR");
        VkMemoryFdPropertiesKHR fp = { VK_STRUCTURE_TYPE_MEMORY_FD_PROPERTIES_KHR };
        CHECK(get(dev, kind, buf, &fp));
        VkImportMemoryFdInfoKHR imp = { VK_STRUCTURE_TYPE_IMPORT_MEMORY_FD_INFO_KHR, &flags, kind, buf };
        VkMemoryAllocateInfo mai = { VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO, &imp, size, pick_type(fp.memoryTypeBits & req.memoryTypeBits, 0) };
        CHECK(vkAllocateMemory(dev, &mai, NULL, &shared_mem));
    }
    CHECK(vkBindBufferMemory(dev, shared, shared_mem, 0));

    /* A host-visible buffer of the driver's own to copy through. */
    VkBuffer host = make_buffer(size, 0);
    vkGetBufferMemoryRequirements(dev, host, &req);
    VkMemoryAllocateInfo hai = { VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO, &flags, req.size,
                                 pick_type(req.memoryTypeBits, VK_MEMORY_PROPERTY_HOST_VISIBLE_BIT | VK_MEMORY_PROPERTY_HOST_COHERENT_BIT) };
    VkDeviceMemory host_mem;
    CHECK(vkAllocateMemory(dev, &hai, NULL, &host_mem));
    CHECK(vkBindBufferMemory(dev, host, host_mem, 0));
    uint32_t *h;
    CHECK(vkMapMemory(dev, host_mem, 0, size, 0, (void **)&h));

    size_t words = size / 4, bad_in = 0, bad_out = 0;
    for (int round = 1; round <= 5; round++) {
        /* CPU writes, GPU reads at once (no flush of any kind). */
        for (size_t i = 0; i < words; i++)
            p[i] = (uint32_t)(i * 2654435761u) ^ round;
        copy_and_wait(shared, host, size);
        for (size_t i = 0; i < words; i++)
            bad_in += h[i] != ((uint32_t)(i * 2654435761u) ^ round);
        /* GPU writes, CPU reads. */
        for (size_t i = 0; i < words; i++)
            h[i] = (uint32_t)i * 7 + round;
        copy_and_wait(host, shared, size);
        for (size_t i = 0; i < words; i++)
            bad_out += p[i] != (uint32_t)i * 7 + round;
    }
    double with = submit_cost(200);
    /* A protection change in the range (what write watching and guards do). */
    double t = now_ms();
    for (int i = 0; i < 200; i++) {
        mprotect(p, size, PROT_READ);
        mprotect(p, size, PROT_READ | PROT_WRITE);
        p[i * 1024] = i;
        copy_and_wait(VK_NULL_HANDLE, VK_NULL_HANDLE, 0);
    }
    double after_protect = (now_ms() - t) / 200;
    printf("%s, %zu MiB: words wrong CPU->GPU %zu, GPU->CPU %zu (of %zu each); a submission %.3f ms alone, %.3f ms with it, "
           "%.3f ms after a protection change in it\n",
           userptr ? "userptr" : "udmabuf", mib, bad_in, bad_out, words * 5, alone, with, after_protect);
    return bad_in || bad_out;
}
