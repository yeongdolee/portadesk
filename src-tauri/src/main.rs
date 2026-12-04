// PortaDesk — entry point.
// The real app lives in lib.rs so `cargo check` / tests can use it too.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    portadesk_lib::run();
}
