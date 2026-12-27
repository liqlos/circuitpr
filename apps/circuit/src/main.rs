fn main() -> std::process::ExitCode {
    match circuit::cli::run() {
        Ok(code) => std::process::ExitCode::from(code),
        Err(e) => {
            eprintln!("circuit: {e:#}");
            std::process::ExitCode::from(2)
        }
    }
}
