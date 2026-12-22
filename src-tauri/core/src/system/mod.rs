mod gpu;
mod system_info;

pub use gpu::gpu_label;
pub use system_info::{SystemInfo, kernel_release, platform_name, processor_name, total_memory_mb};
