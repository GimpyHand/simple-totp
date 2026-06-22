mod cli;
mod error;
mod gui;
mod import;
mod paths;
mod totp;
mod vault;

use error::AppResult;
use paths::AppPaths;

fn main() {
    if let Err(err) = run() {
        eprintln!("error: {err}");
        std::process::exit(1);
    }
}

fn run() -> AppResult<()> {
    let paths = AppPaths::resolve()?;

    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        gui::run(paths)
    } else {
        cli::run(args)
    }
}
