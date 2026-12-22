mod gpu;
mod system_info;

pub use system_info::{SystemInfo, kernel_release, platform_name, processor_name, total_memory_mb};
