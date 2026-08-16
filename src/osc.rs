use std::{
    net::{IpAddr, Ipv4Addr},
    sync::Arc,
};

use anyhow::{Context as _, Result};
use tokio::sync::OnceCell;
use vrchat_osc::{
    VRChatOSC,
    rosc::{OscMessage, OscPacket, OscType},
};

use crate::config::{CHATBOX_ADDRESS, vrchat_osc_address};

pub(crate) struct OscSender {
    client: OnceCell<Arc<VRChatOSC>>,
}

impl OscSender {
    pub(crate) fn new() -> Self {
        Self {
            client: OnceCell::new(),
        }
    }

    pub(crate) async fn send_chat(&self, message: String) -> Result<()> {
        let client = self
            .client
            .get_or_try_init(|| async {
                VRChatOSC::new(Some(IpAddr::V4(Ipv4Addr::LOCALHOST))).await
            })
            .await
            .context("OSCクライアントの初期化に失敗しました")?;

        let packet = OscPacket::Message(OscMessage {
            addr: CHATBOX_ADDRESS.to_owned(),
            args: vec![OscType::String(message), OscType::Bool(true), OscType::Bool(true)],
        });

        client
            .send_to_addr(packet, vrchat_osc_address())
            .await
            .context("VRChatへのOSC送信に失敗しました")
    }
}
