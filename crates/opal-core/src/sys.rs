//! Machine probes used to keep indexing polite: free memory and power source.

/// Bytes the OS can hand out now without swapping (free + reclaimable).
pub fn available_memory() -> u64 {
    let mut sys = sysinfo::System::new();
    sys.refresh_memory();
    sys.available_memory()
}

pub fn total_memory() -> u64 {
    let mut sys = sysinfo::System::new();
    sys.refresh_memory();
    sys.total_memory()
}

/// True when running on battery. Desktops and unknown states count as mains power.
#[cfg(target_os = "macos")]
pub fn on_battery() -> bool {
    std::process::Command::new("pmset")
        .args(["-g", "batt"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).contains("'Battery Power'"))
        .unwrap_or(false)
}

#[cfg(windows)]
pub fn on_battery() -> bool {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut s = SYSTEM_POWER_STATUS::default();
    // ACLineStatus: 0 = offline (battery), 1 = online, 255 = unknown.
    unsafe { GetSystemPowerStatus(&mut s) }.is_ok() && s.ACLineStatus == 0
}

#[cfg(not(any(target_os = "macos", windows)))]
pub fn on_battery() -> bool {
    false
}

#[cfg(test)]
mod tests {
    #[test]
    fn memory_probes_report_something() {
        let (avail, total) = (super::available_memory(), super::total_memory());
        assert!(avail > 0 && total >= avail, "{avail} / {total}");
    }
}
