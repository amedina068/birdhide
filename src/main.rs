use std::process::ExitCode;

// mimalloc handles a server's many small, short-lived allocations across threads faster than the system allocator...
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> ExitCode {
    // The console has its own option, but it prints the version of the framework.
    if std::env::args()
        .nth(1)
        .is_some_and(|argument| argument == "--version" || argument == "-V")
    {
        println!("Plume {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }

    app::configure().run()
}
