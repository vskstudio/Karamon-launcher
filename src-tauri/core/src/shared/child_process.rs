use std::io::{self, Read};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const POLL: Duration = Duration::from_millis(20);

#[cfg(windows)]
pub(crate) fn without_console(command: &mut Command) -> &mut Command {
    use std::os::windows::process::CommandExt;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW)
}

#[cfg(not(windows))]
pub(crate) fn without_console(command: &mut Command) -> &mut Command {
    command
}

#[cfg(windows)]
pub(crate) fn detached(command: &mut Command) -> &mut Command {
    use std::os::windows::process::CommandExt;

    const NEW_GROUP_WITHOUT_WINDOW: u32 = 0x0800_0200;
    command.creation_flags(NEW_GROUP_WITHOUT_WINDOW)
}

#[cfg(unix)]
pub(crate) fn detached(command: &mut Command) -> &mut Command {
    use std::os::unix::process::CommandExt;

    command.process_group(0)
}

pub(crate) fn banner_within(command: &mut Command, limit: Duration) -> io::Result<Option<String>> {
    let mut child = without_console(command)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if started.elapsed() >= limit {
            child.kill()?;
            child.wait()?;
            return Ok(None);
        }
        thread::sleep(POLL);
    };
    if !status.success() {
        return Ok(None);
    }
    let errors = child
        .stderr
        .take()
        .map(read_lossy)
        .transpose()?
        .unwrap_or_default();
    if !errors.is_empty() {
        return Ok(Some(errors));
    }
    child.stdout.take().map(read_lossy).transpose()
}

fn read_lossy(mut stream: impl Read) -> io::Result<String> {
    let mut bytes = Vec::new();
    stream.read_to_end(&mut bytes)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}
