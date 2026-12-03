//! The physical memory the system has available, which sizes the liveness graph's budget and
//! the spill tier's default `--spill-ram`. warpspec-metal includes this file by path for the
//! Metal spill tier's default

/// Bytes of physical memory available now: `MemAvailable` from `/proc/meminfo` on Linux
#[cfg(target_os = "linux")]
pub fn available() -> Option<u64> {
    let info = std::fs::read_to_string("/proc/meminfo").ok()?;
    let line = info.lines().find(|l| l.starts_with("MemAvailable:"))?;
    let kb: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    kb.checked_mul(1024)
}

/// Bytes of physical memory available now: `ullAvailPhys` from `GlobalMemoryStatusEx`
#[cfg(windows)]
pub fn available() -> Option<u64> {
    /// MEMORYSTATUSEX
    #[repr(C)]
    struct MemoryStatusEx {
        length: u32,
        memory_load: u32,
        total_phys: u64,
        avail_phys: u64,
        total_page_file: u64,
        avail_page_file: u64,
        total_virtual: u64,
        avail_virtual: u64,
        avail_extended_virtual: u64,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalMemoryStatusEx(buffer: *mut MemoryStatusEx) -> i32;
    }

    let mut status = MemoryStatusEx {
        length: size_of::<MemoryStatusEx>() as u32,
        memory_load: 0,
        total_phys: 0,
        avail_phys: 0,
        total_page_file: 0,
        avail_page_file: 0,
        total_virtual: 0,
        avail_virtual: 0,
        avail_extended_virtual: 0,
    };
    // SAFETY: the buffer is a MEMORYSTATUSEX with dwLength set, as the call requires
    let ok = unsafe { GlobalMemoryStatusEx(&mut status) } != 0;
    ok.then_some(status.avail_phys)
}

/// Bytes of physical memory available now on macOS: the free (speculative included) and
/// inactive pages of `host_statistics64`, which the kernel hands out without swapping. Apple
/// silicon's GPU allocates from the same memory
#[cfg(target_os = "macos")]
pub fn available() -> Option<u64> {
    /// `vm_statistics64`, of which only the page counts at the front are read
    #[repr(C)]
    struct VmStatistics64 {
        free_count: u32,
        active_count: u32,
        inactive_count: u32,
        wire_count: u32,
        /// The other 34 words of its 152 bytes
        rest: [u32; 34],
    }

    /// HOST_VM_INFO64
    const HOST_VM_INFO64: i32 = 4;

    unsafe extern "C" {
        fn mach_host_self() -> u32;
        fn mach_task_self() -> u32;
        fn mach_port_deallocate(task: u32, name: u32) -> i32;
        fn host_statistics64(host: u32, flavor: i32, info: *mut i32, count: *mut u32) -> i32;
        fn host_page_size(host: u32, size: *mut usize) -> i32;
    }

    let mut st = VmStatistics64 {
        free_count: 0,
        active_count: 0,
        inactive_count: 0,
        wire_count: 0,
        rest: [0; 34],
    };
    // HOST_VM_INFO64_COUNT, the struct's size in 32-bit words
    let mut count = (size_of::<VmStatistics64>() / 4) as u32;
    let mut page = 0usize;
    // SAFETY: the buffer is a vm_statistics64 of `count` words and `page` a vm_size_t, as the
    // calls require; the host port right mach_host_self added is given back
    let ok = unsafe {
        let host = mach_host_self();
        let ok = host_statistics64(host, HOST_VM_INFO64, (&raw mut st).cast(), &mut count) == 0
            && host_page_size(host, &mut page) == 0;
        mach_port_deallocate(mach_task_self(), host);
        ok
    };
    ok.then(|| (u64::from(st.free_count) + u64::from(st.inactive_count)) * page as u64)
}

/// Unknown on other systems, where the callers fall back to no budget or ask for one
#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
pub fn available() -> Option<u64> {
    None
}

#[cfg(test)]
mod tests {
    #[test]
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    fn available_memory_is_read() {
        let bytes = super::available().expect("this system reports its available memory");
        // every machine that runs the tests has more than 16 MiB free
        assert!(bytes > 16 << 20, "{bytes} bytes available");
    }
}
