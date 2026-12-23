use std::fmt;

#[derive(Clone, Copy)]
pub struct Feedback<'run> {
    on_status: &'run (dyn Fn(&str) + Sync),
    on_progress: &'run (dyn Fn(f64) + Sync),
}

impl fmt::Debug for Feedback<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Feedback").finish_non_exhaustive()
    }
}

impl<'run> Feedback<'run> {
    pub fn new(
        on_status: &'run (dyn Fn(&str) + Sync),
        on_progress: &'run (dyn Fn(f64) + Sync),
    ) -> Self {
        Self {
            on_status,
            on_progress,
        }
    }

    pub(crate) fn status(&self, message: impl AsRef<str>) {
        (self.on_status)(message.as_ref());
    }

    pub(crate) fn progress(&self, fraction: f64) {
        (self.on_progress)(fraction);
    }
}
