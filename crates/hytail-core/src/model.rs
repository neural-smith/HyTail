//! Bridge session types shared by every platform.
//!
//! The desktop worker and the Android service both report through
//! [`Event`], and both accept a [`Work`] request, so the interface is the
//! same wherever it runs.
use std::net::Ipv4Addr;

use serde::Deserialize;
use serde_json::Value;

use crate::{generic::Protocol, join_detect::JoinPreset};

/// What the bridge reports while it runs.
pub enum Event {
    DetectedPreset(JoinPreset),
    Ready { code: String, details: String },
    Error(String),
    Stopped,
    Stats(Box<TunnelStats>),
}

/// What to bridge.
pub enum Work {
    HostHytale { original: Value, port: u16 },
    HostGeneric { name: String, preset: String, protocol: Protocol, ports: Vec<u16>, target: Ipv4Addr },
    JoinCode { input: String, preset: String, local_port: Option<Vec<u16>> },
}

#[derive(Clone, Default, Debug, Deserialize)]
#[serde(default)]
pub struct ServiceProbe {
    pub port: u16,
    pub protocol: String,
    pub status: String,
}

/// The bridge's own status, as written to the stats file on desktop and
/// returned by the Android service.
#[derive(Clone, Default, Debug, Deserialize)]
#[serde(default)]
pub struct TunnelStats {
    pub phase: String,
    pub last_error: String,
    pub retry_attempt: u32,
    pub retry_seconds: u32,
    pub last_connected_unix: i64,
    pub service_status: String,
    pub service_ports: Vec<ServiceProbe>,
    pub local_port_policy: String,
    pub mode: String,
    pub protocol: String,
    pub target_ip: String,
    pub remote_port: u16,
    pub remote_ports: Vec<u16>,
    pub local_ports: Vec<u16>,
    pub tunnel_tx_packets: u64,
    pub tunnel_rx_packets: u64,
    pub tunnel_tx_bytes: u64,
    pub tunnel_rx_bytes: u64,
    pub active_flows: i64,
    pub last_activity_unix: i64,
    pub uptime_seconds: i64,
    pub path: String,
    pub direct_endpoint: String,
    pub derp_region: String,
    pub latency_ms: f64,
    pub path_error: String,
}
