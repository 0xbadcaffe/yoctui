// CLI output can be piped to a reader that exits early. Keep the command
// running through cleanup and report all other output errors to the caller.
pub(crate) fn output_result(result: std::io::Result<()>) -> std::io::Result<()> {
    match result {
        Err(error) if error.kind() == std::io::ErrorKind::BrokenPipe => Ok(()),
        result => result,
    }
}

macro_rules! cli_println {
    ($($args:tt)*) => {{
        use std::io::Write as _;
        $crate::cli_output::output_result(writeln!(std::io::stdout().lock(), $($args)*))
    }};
}
