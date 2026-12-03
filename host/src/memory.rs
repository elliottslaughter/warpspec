//! The physical memory the system has available, which sizes the liveness graph's budget and
//! the spill tier's default `--spill-ram`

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

/// Unknown on other systems, where the callers fall back to no budget or ask for one
#[cfg(not(any(target_os = "linux", windows)))]
pub fn available() -> Option<u64> {
    None
}

#[cfg(test)]
mod tests {
    #[test]
    #[cfg(any(target_os = "linux", windows))]
    fn available_memory_is_read() {
        let bytes = super::available().expect("this system reports its available memory");
        // every machine that runs the tests has more than 16 MiB free
        assert!(bytes > 16 << 20, "{bytes} bytes available");
    }
}
