#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
#[cfg(target_os = "windows")]
mod clipboard_viewer;
mod config;
#[cfg(target_os = "windows")]
mod hotkey;
mod osc;
mod overlay;
mod platform;
#[cfg(target_os = "windows")]
mod tray;

fn main() {
    app::run();
}
