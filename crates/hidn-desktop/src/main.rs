#![windows_subsystem = "windows"]
mod engine;
mod shell;
#[cfg(feature = "installed")]
mod updates;

fn main() {
    shell::start();
}
