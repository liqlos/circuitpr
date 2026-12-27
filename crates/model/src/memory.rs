//! Available physical memory, including the current cgroup on Linux.
#[cfg(target_os = "linux")]
pub fn available_memory() -> Option<usize> {
    let info = std::fs::read_to_string("/proc/meminfo").ok()?;
    let available = info.lines().find_map(|line| {
        line.strip_prefix("MemAvailable:")?
            .split_whitespace()
            .next()?
            .parse::<usize>()
            .ok()?
            .checked_mul(1024)
    })?;
    let cgroup = || -> Option<usize> {
        let max = std::fs::read_to_string("/sys/fs/cgroup/memory.max")
            .ok()?
            .trim()
            .parse::<usize>()
            .ok()?;
        let used = std::fs::read_to_string("/sys/fs/cgroup/memory.current")
            .ok()?
            .trim()
            .parse::<usize>()
            .ok()?;
        Some(max.saturating_sub(used))
    };
    Some(cgroup().map_or(available, |n| n.min(available)))
}

#[cfg(target_os = "macos")]
#[allow(deprecated)]
pub fn available_memory() -> Option<usize> {
    unsafe {
        unsafe extern "C" {
            fn mach_port_deallocate(
                task: libc::mach_port_t,
                name: libc::mach_port_t,
            ) -> libc::kern_return_t;
        }
        let host = libc::mach_host_self();
        let mut stats: libc::vm_statistics64 = std::mem::zeroed();
        let mut count = libc::HOST_VM_INFO64_COUNT;
        let status = libc::host_statistics64(
            host,
            libc::HOST_VM_INFO64,
            (&mut stats as *mut libc::vm_statistics64).cast(),
            &mut count,
        );
        mach_port_deallocate(libc::mach_task_self(), host);
        let page = libc::sysconf(libc::_SC_PAGESIZE);
        if status != 0 || page <= 0 {
            return None;
        }
        (stats.free_count as usize)
            .saturating_add(stats.inactive_count as usize)
            .checked_mul(page as usize)
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub fn available_memory() -> Option<usize> {
    None
}
