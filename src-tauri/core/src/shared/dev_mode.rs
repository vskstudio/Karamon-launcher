use std::env;

pub(crate) const DEV_JVM_FLAG: &str = "-Dkaramon.dev=true";

pub(crate) fn dev_mode(configured: bool) -> bool {
    configured
        || env::args_os().any(|argument| argument == "--dev")
        || env::var_os("KARAMON_DEV").is_some_and(|value| value == "1")
}
