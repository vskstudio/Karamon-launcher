mod java_detector;
mod java_provisioner;
mod java_runtime;

pub use java_detector::JavaDetector;
pub use java_provisioner::{JavaError, JavaProvisioner};
pub use java_runtime::{JavaInstall, java_major, newest_java_first};
