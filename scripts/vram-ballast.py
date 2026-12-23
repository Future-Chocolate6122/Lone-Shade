#!/usr/bin/env python3
"""Holds video memory while a session runs, as the player's other programs do.

    python scripts/vram-ballast.py <MiB> <seconds>

The game's budget is what the others leave: 6,626 MiB in the player's session of 2026-12-22, whose
frames' GPU time went from 21 to 80 ms after a level's load, 7,100 in the route's sessions. The memory
is cleared again every 100 ms, so that Windows counts it as in use. Freed at the end or when killed.
"""
import ctypes as C
import sys
import time

vk = C.WinDLL("vulkan-1")
P, U32, U64 = C.c_void_p, C.c_uint32, C.c_uint64
for n in ("vkGetDeviceQueue", "vkGetPhysicalDeviceMemoryProperties", "vkGetBufferMemoryRequirements", "vkCmdFillBuffer"):
    getattr(vk, n).restype = None


def struct(name, *fields):
    return type(name, (C.Structure,), {"_fields_": list(fields)})


HEAD = (("sType", U32), ("pNext", P))
InstanceInfo = struct("InstanceInfo", *HEAD, ("flags", U32), ("app", P), ("nl", U32), ("layers", P), ("ne", U32), ("exts", P))
QueueInfo = struct("QueueInfo", *HEAD, ("flags", U32), ("family", U32), ("count", U32), ("prio", P))
DeviceInfo = struct("DeviceInfo", *HEAD, ("flags", U32), ("nq", U32), ("queues", P), ("nl", U32), ("layers", P), ("ne", U32), ("exts", P), ("features", P))
BufferInfo = struct("BufferInfo", *HEAD, ("flags", U32), ("size", U64), ("usage", U32), ("sharing", U32), ("nf", U32), ("families", P))
Req = struct("Req", ("size", U64), ("align", U64), ("bits", U32))
AllocInfo = struct("AllocInfo", *HEAD, ("size", U64), ("type", U32))
PoolInfo = struct("PoolInfo", *HEAD, ("flags", U32), ("family", U32))
CmdInfo = struct("CmdInfo", *HEAD, ("pool", U64), ("level", U32), ("count", U32))
BeginInfo = struct("BeginInfo", *HEAD, ("flags", U32), ("inherit", P))
SubmitInfo = struct("SubmitInfo", *HEAD, ("nw", U32), ("waits", P), ("stages", P), ("nc", U32), ("cmds", P), ("ns", U32), ("signals", P))


class MemProps(C.Structure):
    _fields_ = [("nt", U32), ("types", U32 * 2 * 32), ("nh", U32), ("heaps", U64 * 2 * 16)]


def ok(r, what):
    if r != 0:
        raise SystemExit(f"{what}: VkResult {r}")


def main():
    mib, seconds = int(sys.argv[1]), float(sys.argv[2])
    inst, n = P(), U32(1)
    ok(vk.vkCreateInstance(C.byref(InstanceInfo(sType=1)), None, C.byref(inst)), "instance")
    gpu = P()
    r = vk.vkEnumeratePhysicalDevices(inst, C.byref(n), C.byref(gpu))
    if r not in (0, 5):
        ok(r, "device list")
    prio = C.c_float(1.0)
    q = QueueInfo(sType=2, family=0, count=1, prio=C.addressof(prio))
    dev, queue = P(), P()
    ok(vk.vkCreateDevice(gpu, C.byref(DeviceInfo(sType=3, nq=1, queues=C.addressof(q))), None, C.byref(dev)), "device")
    vk.vkGetDeviceQueue(dev, U32(0), U32(0), C.byref(queue))
    props = MemProps()
    vk.vkGetPhysicalDeviceMemoryProperties(gpu, C.byref(props))
    bufs = []
    for _ in range(mib // 64):
        b, req, mem = U64(), Req(), U64()
        ok(vk.vkCreateBuffer(dev, C.byref(BufferInfo(sType=12, size=64 << 20, usage=2)), None, C.byref(b)), "buffer")
        vk.vkGetBufferMemoryRequirements(dev, b, C.byref(req))
        # The first type of the card's own memory the buffer takes.
        t = next(i for i in range(props.nt) if req.bits >> i & 1 and props.types[i][0] & 1)
        ok(vk.vkAllocateMemory(dev, C.byref(AllocInfo(sType=5, size=req.size, type=t)), None, C.byref(mem)), "memory")
        ok(vk.vkBindBufferMemory(dev, b, mem, U64(0)), "bind")
        bufs.append(b)
    pool, cmd = U64(), P()
    ok(vk.vkCreateCommandPool(dev, C.byref(PoolInfo(sType=39, family=0)), None, C.byref(pool)), "pool")
    ok(vk.vkAllocateCommandBuffers(dev, C.byref(CmdInfo(sType=40, pool=pool.value, count=1)), C.byref(cmd)), "commands")
    ok(vk.vkBeginCommandBuffer(cmd, C.byref(BeginInfo(sType=42))), "begin")
    for b in bufs:
        # (4 KiB of each: enough to use it, nothing for the card to do.)
        vk.vkCmdFillBuffer(cmd, b, U64(0), U64(4096), U32(0))
    ok(vk.vkEndCommandBuffer(cmd), "end")
    s = SubmitInfo(sType=4, nc=1, cmds=C.addressof(cmd))
    print(f"holding {64 * len(bufs)} MiB for {seconds:.0f} s", flush=True)
    end = time.time() + seconds
    while time.time() < end:
        ok(vk.vkQueueSubmit(queue, U32(1), C.byref(s), U64(0)), "submit")
        ok(vk.vkQueueWaitIdle(queue), "wait")
        time.sleep(0.1)


if __name__ == "__main__":
    main()
