use std::net::{Ipv4Addr, SocketAddr};

pub(crate) const CHATBOX_ADDRESS: &str = "/chatbox/input";
pub(crate) const VRCHAT_OSC_PORT: u16 = 9000;
pub(crate) const MAX_CHATBOX_CHARS: usize = 144;
pub(crate) const WINDOW_WIDTH: f32 = 640.0;
pub(crate) const WINDOW_HEIGHT: f32 = 84.0;

pub(crate) fn vrchat_osc_address() -> SocketAddr {
    SocketAddr::from((Ipv4Addr::LOCALHOST, VRCHAT_OSC_PORT))
}
