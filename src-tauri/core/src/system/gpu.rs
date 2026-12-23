use std::path::Path;
use std::process::Command;
use std::time::Duration;

use crate::shared::child_process::banner_within;
use crate::shared::files;
use crate::shared::pattern::Pattern;

const QUERY_LIMIT: Duration = Duration::from_secs(5);
const DISPLAY_ADAPTERS: &str =
    r"HKLM\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";

static REGISTRY_DEVICE: Pattern = Pattern::new(r"(?i)ven_([0-9a-f]{4})(?:&dev_([0-9a-f]{4}))?\b");
static DRM_DEVICE: Pattern = Pattern::new(r"(?i)0x([0-9a-f]{4})\b(?:\s+0x([0-9a-f]{4})\b)?");
static MAC_DEVICE: Pattern =
    Pattern::new(r"(?i)vendor[^\n]*\(0x([0-9a-f]{4})\)(?:\s*device id: 0x([0-9a-f]{4}))?");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct GpuDevice {
    pub(super) vendor: u32,
    pub(super) device: u32,
}

pub(crate) fn gpu_label() -> Option<String> {
    label_of(&gpu_devices())
}

pub(super) fn gpu_devices() -> Vec<GpuDevice> {
    if cfg!(target_os = "linux") {
        return drm_devices();
    }
    let (pattern, answer) = if cfg!(windows) {
        let mut query = Command::new("reg");
        query.args(["query", DISPLAY_ADAPTERS, "/s", "/v", "MatchingDeviceId"]);
        (&REGISTRY_DEVICE, banner_within(&mut query, QUERY_LIMIT))
    } else {
        let mut query = Command::new("system_profiler");
        query.arg("SPDisplaysDataType");
        (&MAC_DEVICE, banner_within(&mut query, QUERY_LIMIT))
    };
    devices_in(pattern, &answer.ok().flatten().unwrap_or_default())
}

fn label_of(devices: &[GpuDevice]) -> Option<String> {
    let labels: Vec<String> = devices
        .iter()
        .map(|gpu| format!("{:04x}:{:04x}", gpu.vendor, gpu.device))
        .collect();
    (!labels.is_empty()).then(|| labels.join(", "))
}

fn drm_devices() -> Vec<GpuDevice> {
    let drm = Path::new("/sys/class/drm");
    files::names_in(drm)
        .iter()
        .filter(|name| !name.contains('-'))
        .filter_map(|name| {
            let card = drm.join(name).join("device");
            let vendor = files::read_text(&card.join("vendor")).ok()?;
            let device = files::read_text(&card.join("device")).unwrap_or_default();
            Some(format!("{vendor} {device}"))
        })
        .flat_map(|ids| devices_in(&DRM_DEVICE, &ids))
        .collect()
}

fn devices_in(pattern: &Pattern, text: &str) -> Vec<GpuDevice> {
    let hexadecimal = |digits: &str| u32::from_str_radix(digits, 16).ok();
    pattern
        .captures_all(text)
        .iter()
        .filter_map(|found| {
            Some(GpuDevice {
                vendor: hexadecimal(found.get(1)?.as_str())?,
                device: found
                    .get(2)
                    .and_then(|device| hexadecimal(device.as_str()))
                    .unwrap_or_default(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn label(pattern: &Pattern, text: &str) -> Option<String> {
        label_of(&devices_in(pattern, text))
    }

    #[test]
    fn devices_are_read_from_each_system() {
        assert_eq!(
            label(&DRM_DEVICE, "0x10de\n 0x2684\n").unwrap(),
            "10de:2684"
        );
        let registry = r"    MatchingDeviceId    REG_SZ    PCI\VEN_8086&DEV_9BC4&SUBSYS_0A201028";
        assert_eq!(label(&REGISTRY_DEVICE, registry).unwrap(), "8086:9bc4");
        let profiler = "      Vendor: Intel\n      Vendor: AMD (0x1002)\n      Device ID: 0x7340\n";
        assert_eq!(label(&MAC_DEVICE, profiler).unwrap(), "1002:7340");
        assert_eq!(
            label(&MAC_DEVICE, "Vendor: Apple (0x106b)").unwrap(),
            "106b:0000"
        );
        assert_eq!(label(&MAC_DEVICE, ""), None);
    }
}
