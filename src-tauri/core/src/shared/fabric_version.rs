use std::fmt;

use super::pattern::Pattern;

const BUILT_WITH: &str = "0.18.4";

static RELEASE: Pattern = Pattern::new(r"^[0-9]{1,4}\.[0-9]{1,4}\.[0-9]{1,4}$");

/// A released version of the Fabric loader, safe in an address and in a file name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FabricVersion(String);

impl FabricVersion {
    pub(crate) fn parse(text: &str) -> Option<Self> {
        RELEASE.is_match(text).then(|| Self(text.to_owned()))
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

impl Default for FabricVersion {
    fn default() -> Self {
        Self(BUILT_WITH.to_owned())
    }
}

impl fmt::Display for FabricVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_three_plain_numbers_are_a_version() {
        for version in ["0.18.4", "0.19.5", "1.0.0"] {
            assert_eq!(FabricVersion::parse(version).unwrap().as_str(), version);
        }
        for refused in [
            "",
            "0.19",
            "0.19.5.1",
            "0.19.5\n",
            " 0.19.5",
            "0.19.5/../../x",
            "../../../x",
            "0.19.5?x=1",
            "0.19.5+build.1",
            "0.19.55555",
            "٠.١٩.٥",
        ] {
            assert_eq!(FabricVersion::parse(refused), None, "{refused:?}");
        }
    }
}
