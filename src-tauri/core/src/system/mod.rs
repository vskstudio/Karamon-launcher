mod gpu;
mod system_info;

pub(crate) use gpu::gpu_label;
pub use system_info::{SystemInfo, platform_name, processor_name};
pub(crate) use system_info::{kernel_release, total_memory_mb};
