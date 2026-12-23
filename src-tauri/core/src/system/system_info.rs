use std::env::consts::{ARCH, OS};
use std::thread;

use serde::Serialize;
use sysinfo::System;

use super::gpu::gpu_devices;
use crate::potato::hardware::{HardwareFacts, low_end_reasons, memory_cap_mb};

const BYTES_PER_MB: u64 = 1024 * 1024;

/// The machine, as the interface and the first settings need it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemInfo {
    /// The RAM in mebibytes, or zero when unknown.
    pub total_mem_mb: u64,
    pub(crate) free_mem_mb: u64,
    pub(crate) cpu_count: usize,
    pub(crate) platform: &'static str,
    pub(crate) arch: &'static str,
    pub(crate) app_version: String,
    /// Why the machine counts as a weak one, empty for a strong one.
    pub low_end_reasons: Vec<String>,
    pub(crate) potato_memory_cap_mb: Option<u64>,
}

impl SystemInfo {
    /// Reads the machine now.
    pub fn read(app_version: &str) -> Self {
        let memory = memory();
        let total_mem_mb = megabytes(memory.as_ref().map_or(0, System::total_memory));
        let cpu_count = thread::available_parallelism().map_or(0, usize::from);
        Self {
            total_mem_mb,
            free_mem_mb: megabytes(memory.as_ref().map_or(0, System::available_memory)),
            cpu_count,
            platform: platform_name(),
            arch: processor_name(),
            app_version: app_version.to_owned(),
            low_end_reasons: low_end_reasons(&HardwareFacts {
                total_mem_mb,
                cpu_count,
                gpu_vendors: gpu_devices().iter().map(|gpu| gpu.vendor).collect(),
            }),
            potato_memory_cap_mb: memory_cap_mb(total_mem_mb),
        }
    }
}

pub(crate) fn total_memory_mb() -> u64 {
    megabytes(memory().as_ref().map_or(0, System::total_memory))
}

pub(crate) fn kernel_release() -> String {
    if cfg!(windows) {
        let build = System::kernel_version().unwrap_or_default();
        return format!("10.0.{build}");
    }
    System::kernel_version().unwrap_or_default()
}

/// The name of the system, as Node.js spells it.
pub fn platform_name() -> &'static str {
    match OS {
        "macos" => "darwin",
        "windows" => "win32",
        other => other,
    }
}

/// The name of the processor family, as Node.js spells it.
pub fn processor_name() -> &'static str {
    match ARCH {
        "x86_64" => "x64",
        "x86" => "ia32",
        "aarch64" => "arm64",
        other => other,
    }
}

fn memory() -> Option<System> {
    let mut system = System::new().ok()?;
    system.refresh_memory();
    Some(system)
}

fn megabytes(bytes: u64) -> u64 {
    bytes.saturating_add(BYTES_PER_MB / 2) / BYTES_PER_MB
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_machine_is_described() {
        let info = SystemInfo::read("2.0.11");
        assert!(info.total_mem_mb > 0 && info.free_mem_mb <= info.total_mem_mb);
        assert!(info.cpu_count > 0);
        assert_ne!(kernel_release(), "");
    }
}
