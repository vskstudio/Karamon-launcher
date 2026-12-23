use crate::shared::pattern::Pattern;

pub(crate) const PACK_MIN_MEMORY_MB: u64 = 4096;
const LOW_RAM_MB: u64 = 8704;
const VERY_LOW_RAM_MB: u64 = 4608;
const VERY_LOW_RAM_CAP_MB: u64 = 2048;
const FEW_THREADS: usize = 4;
const FIRST_RUN_RAM_PERCENT: u64 = 60;
const MEMORY_STEP_MB: u64 = 512;
const INTEL: u32 = 0x8086;
const DISCRETE_VENDORS: [u32; 3] = [0x10de, 0x1002, 0x1022];

static GC_FLAG: Pattern = Pattern::new(r"-XX:[+]Use\w*GC\b");

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct HardwareFacts {
    pub(crate) total_mem_mb: u64,
    pub(crate) cpu_count: usize,
    pub(crate) gpu_vendors: Vec<u32>,
}

pub(crate) fn low_end_reasons(facts: &HardwareFacts) -> Vec<String> {
    let mut reasons = Vec::new();
    if (1..=LOW_RAM_MB).contains(&facts.total_mem_mb) {
        reasons.push(format!("{} Go de RAM", gigabytes(facts.total_mem_mb)));
    }
    let mut real = facts
        .gpu_vendors
        .iter()
        .filter(|vendor| **vendor == INTEL || DISCRETE_VENDORS.contains(vendor))
        .peekable();
    if real.peek().is_some() && real.all(|vendor| *vendor == INTEL) {
        reasons.push("carte graphique intégrée".to_owned());
    }
    if (1..=FEW_THREADS).contains(&facts.cpu_count) {
        reasons.push(format!("{} threads", facts.cpu_count));
    }
    reasons
}

pub(crate) fn memory_cap_mb(total_mem_mb: u64) -> Option<u64> {
    if total_mem_mb == 0 || total_mem_mb > LOW_RAM_MB {
        None
    } else if total_mem_mb > VERY_LOW_RAM_MB {
        Some(PACK_MIN_MEMORY_MB)
    } else {
        Some(VERY_LOW_RAM_CAP_MB)
    }
}

pub(crate) fn capped_memory_mb(total_mem_mb: u64, configured_mb: u64) -> u64 {
    memory_cap_mb(total_mem_mb).map_or(configured_mb, |cap| configured_mb.min(cap))
}

pub(crate) fn first_run_memory_mb(total_mem_mb: u64, default_mb: u64) -> u64 {
    if let Some(cap) = memory_cap_mb(total_mem_mb) {
        return default_mb.min(cap);
    }
    if total_mem_mb == 0 {
        return default_mb;
    }
    let share = total_mem_mb.saturating_mul(FIRST_RUN_RAM_PERCENT) / 100;
    default_mb.min((share / MEMORY_STEP_MB).saturating_mul(MEMORY_STEP_MB))
}

pub(crate) fn potato_jvm_args(user_args: &str) -> &'static [&'static str] {
    if GC_FLAG.is_match(user_args) {
        return &[];
    }
    &[
        "-XX:+UseG1GC",
        "-XX:MaxGCPauseMillis=50",
        "-XX:+UseStringDeduplication",
    ]
}

pub(crate) fn gigabytes(mem_mb: u64) -> String {
    let tenths = mem_mb.saturating_mul(10).saturating_add(512) / 1024;
    match (tenths / 10, tenths % 10) {
        (whole, 0) => whole.to_string(),
        (whole, tenth) => format!("{whole},{tenth}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_weak_pc_is_told_why() {
        let facts = HardwareFacts {
            total_mem_mb: 7884,
            cpu_count: 4,
            gpu_vendors: vec![INTEL, 0x1414],
        };
        assert_eq!(
            low_end_reasons(&facts),
            ["7,7 Go de RAM", "carte graphique intégrée", "4 threads"]
        );
        let strong = HardwareFacts {
            total_mem_mb: 32000,
            cpu_count: 16,
            gpu_vendors: vec![INTEL, 0x10de],
        };
        assert_eq!(low_end_reasons(&strong), [""; 0]);
        let unknown = HardwareFacts {
            total_mem_mb: 0,
            cpu_count: 0,
            gpu_vendors: vec![],
        };
        assert_eq!(low_end_reasons(&unknown), [""; 0]);
    }

    #[test]
    fn the_first_memory_follows_the_ram() {
        assert_eq!(first_run_memory_mb(4096, 12288), 2048);
        assert_eq!(first_run_memory_mb(8192, 12288), 4096);
        assert_eq!(first_run_memory_mb(16000, 12288), 9216);
        assert_eq!(first_run_memory_mb(64000, 12288), 12288);
        assert_eq!(first_run_memory_mb(0, 12288), 12288);
        assert_eq!(capped_memory_mb(8192, 12288), 4096);
        assert_eq!(capped_memory_mb(16000, 12288), 12288);
    }

    #[test]
    fn the_garbage_collector_of_the_player_wins() {
        assert_eq!(potato_jvm_args("-XX:+UseZGC -Dx=1"), [""; 0]);
        assert_eq!(potato_jvm_args("-XX:MaxGCPauseMillis=20").len(), 3);
    }
}
