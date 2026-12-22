use std::path::Path;
use std::process::Command;
use std::time::Duration;

use crate::shared::child_process::banner_within;
use crate::shared::files;
use crate::shared::pattern::Pattern;

const QUERY_LIMIT: Duration = Duration::from_secs(5);
const DISPLAY_ADAPTERS: &str =
    r"HKLM\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";

static VENDOR: Pattern = Pattern::new(r"(?i)(?:ven_|0x)([0-9a-f]{4})\b");
static MAC_VENDOR: Pattern = Pattern::new(r"(?i)vendor[^\n]*\(0x([0-9a-f]{4})\)");

pub(super) fn gpu_vendors() -> Vec<u32> {
    if cfg!(target_os = "linux") {
        return drm_vendors();
    }
    let (pattern, answer) = if cfg!(windows) {
        let mut query = Command::new("reg");
        query.args(["query", DISPLAY_ADAPTERS, "/s", "/v", "MatchingDeviceId"]);
        (&VENDOR, banner_within(&mut query, QUERY_LIMIT))
    } else {
        let mut query = Command::new("system_profiler");
        query.arg("SPDisplaysDataType");
        (&MAC_VENDOR, banner_within(&mut query, QUERY_LIMIT))
    };
    vendors_in(pattern, &answer.ok().flatten().unwrap_or_default())
}

fn drm_vendors() -> Vec<u32> {
    let drm = Path::new("/sys/class/drm");
    files::names_in(drm)
        .iter()
        .filter(|name| !name.contains('-'))
        .filter_map(|name| files::read_text(&drm.join(name).join("device/vendor")).ok())
        .flat_map(|vendor| vendors_in(&VENDOR, &vendor))
        .collect()
}

fn vendors_in(pattern: &Pattern, text: &str) -> Vec<u32> {
    pattern
        .captures_all(text)
        .iter()
        .filter_map(|found| u32::from_str_radix(found.get(1)?.as_str(), 16).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vendors_are_read_from_each_system() {
        assert_eq!(vendors_in(&VENDOR, "0x10de\n"), [0x10de]);
        let registry = r"    MatchingDeviceId    REG_SZ    PCI\VEN_8086&DEV_9BC4&SUBSYS_0A201028";
        assert_eq!(vendors_in(&VENDOR, registry), [0x8086]);
        let profiler = "      Vendor: Intel\n      Vendor: AMD (0x1002)\n      Device ID: 0x7340\n";
        assert_eq!(vendors_in(&MAC_VENDOR, profiler), [0x1002]);
    }
}
