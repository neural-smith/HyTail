//! HyTail desktop entry: the GUI by default, the CLI when arguments are
//! given. The interface itself lives in `hytail-gui`, shared with Android.
use hytail_core::cli;

fn gui_requested(args: &[String]) -> bool {
    args.is_empty() || (args.len() == 1 && args[0] == "gui")
}

// A Windows console-subsystem executable started from Explorer gets its own
// console window. Detach only when *we* are the sole console process. A shell
// invocation keeps its console and has normal stdout/stderr for CLI commands.
// There can be a brief console flash when launching the GUI from Explorer.
#[cfg(windows)]
fn detach_standalone_gui_console() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetConsoleProcessList(ids: *mut u32, count: u32) -> u32;
        fn FreeConsole() -> i32;
    }
    let mut processes = [0u32; 2];
    let count = unsafe { GetConsoleProcessList(processes.as_mut_ptr(), processes.len() as u32) };
    if count == 1 {
        unsafe { FreeConsole() };
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if gui_requested(&args) {
        #[cfg(windows)]
        detach_standalone_gui_console();
        if let Err(err) = hytail_gui::run() {
            eprintln!("HyTail GUI error: {err}");
            std::process::exit(1);
        }
    } else if let Err(err) = cli::run_from(args, env!("CARGO_PKG_VERSION")) {
        eprintln!("error: {err}");
        eprintln!("Run 'hytail --help' for usage.");
        std::process::exit(2);
    }
}

#[cfg(test)]
mod entry_tests {
    use super::*;
    fn args(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }
    #[test]
    fn gui_only_with_no_args_or_gui_subcommand() {
        assert!(gui_requested(&args(&[])));
        assert!(gui_requested(&args(&["gui"])));
        for argv in [
            args(&["--help"]),
            args(&["-h"]),
            args(&["help"]),
            args(&["host", "minecraft"]),
            args(&["join", "--code", "x"]),
            args(&["gui", "--help"]),
        ] {
            assert!(!gui_requested(&argv));
        }
    }
}
