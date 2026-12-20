//! The bridge session the interface drives, behind one API.
//!
//! Desktop runs the embedded Tailcat helper on a worker thread; Android asks
//! the Java foreground service. The interface only sees
//! [`start`](Session::start), [`stop`](Session::stop),
//! [`poll`](Session::poll) and [`active`](Session::active).
#[cfg(not(target_os = "android"))]
pub use desktop::Session;
#[cfg(target_os = "android")]
pub use android::Session;

/// Desktop: the embedded helper on a worker thread.
#[cfg(not(target_os = "android"))]
mod desktop {
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
        Arc,
    };
    use std::thread::JoinHandle;

    use hytail_core::{
        bridge,
        model::{Event, Work},
    };

    struct Worker {
        stop: Arc<AtomicBool>,
        handle: JoinHandle<()>,
    }

    /// One bridge run, from start until the worker reports `Event::Stopped`.
    #[derive(Default)]
    pub struct Session {
        rx: Option<Receiver<Event>>,
        worker: Option<Worker>,
    }

    impl Session {
        /// Starts `work`. Fails if a session already runs.
        pub fn start(&mut self, work: Work) -> Result<(), String> {
            if self.worker.is_some() {
                return Err("A bridge session is already active".into());
            }
            let (tx, rx) = mpsc::channel();
            let stop = Arc::new(AtomicBool::new(false));
            let handle = bridge::spawn(work, Arc::clone(&stop), tx);
            self.rx = Some(rx);
            self.worker = Some(Worker { stop, handle });
            Ok(())
        }

        /// Asks the bridge to stop; `poll` reports `Event::Stopped` when it has.
        pub fn stop(&mut self) {
            if let Some(worker) = &self.worker {
                worker.stop.store(true, Ordering::Relaxed);
            }
        }

        /// Whether a bridge is running or winding down.
        pub fn active(&self) -> bool {
            self.worker.is_some()
        }

        /// Everything reported since the last call. A final `Event::Stopped`
        /// joins the worker and ends the session.
        pub fn poll(&mut self) -> Vec<Event> {
            let updates: Vec<Event> =
                self.rx.as_ref().map(|rx| rx.try_iter().collect()).unwrap_or_default();
            if updates.iter().any(|event| matches!(event, Event::Stopped)) {
                if let Some(worker) = self.worker.take() {
                    let _ = worker.handle.join();
                }
                self.rx = None;
            }
            updates
        }
    }

    impl Drop for Session {
        fn drop(&mut self) {
            if let Some(worker) = self.worker.take() {
                worker.stop.store(true, Ordering::Relaxed);
                let _ = worker.handle.join();
            }
        }
    }
}

/// Android: the Java foreground service, reached through JNI.
#[cfg(target_os = "android")]
mod android {
    use std::time::{Duration, Instant};

    use hytail_core::{
        join_detect::JoinPreset,
        model::{Event, ServiceProbe, TunnelStats, Work},
        ports,
    };

    use crate::android;

    /// How long a fresh start ignores a "stopped" snapshot. The service keeps
    /// reporting the previous state until it handles the start intent.
    const START_GRACE: Duration = Duration::from_secs(5);
    /// Reuse a snapshot for a moment so hover frames do not each cost JNI.
    const SNAPSHOT_CACHE: Duration = Duration::from_millis(200);

    /// Tracks the service between snapshots. The Java service keeps the
    /// bridge; this only mirrors what it reports.
    #[derive(Default)]
    pub struct Session {
        running: bool,
        /// A non-stopped snapshot seen since the last start.
        saw_active: bool,
        started_at: Option<Instant>,
        last_invite: String,
        last_preset: Option<JoinPreset>,
        cache: Option<(Instant, String)>,
    }

    impl Session {
        /// Hands `work` to the foreground service. Fails only when the JNI
        /// call itself fails; bridge errors arrive later through `poll`.
        pub fn start(&mut self, work: Work) -> Result<(), String> {
            let request = match work {
                Work::HostHytale { original, .. } => serde_json::json!({
                    "action": "host",
                    "preset": "hytale",
                    "protocol": "udp",
                    "port": "1",
                    "target": "127.0.0.1",
                    "name": "Hytale",
                    "original": original.to_string(),
                }),
                Work::HostGeneric { name, preset, protocol, ports, target } => serde_json::json!({
                    "action": "host",
                    "preset": preset,
                    "protocol": protocol.as_str(),
                    "port": ports::csv(&ports),
                    "target": target.to_string(),
                    "name": name,
                    "original": "",
                }),
                Work::JoinCode { input, local_port, .. } => serde_json::json!({
                    "action": "join",
                    "code": input,
                    "bind": "loopback",
                    "localPort": local_port.map(|ports| ports::csv(&ports)).unwrap_or_default(),
                }),
            };
            android::command(&request.to_string())?;
            self.running = true;
            self.saw_active = false;
            self.started_at = Some(Instant::now());
            self.last_invite.clear();
            self.last_preset = None;
            self.cache = None;
            Ok(())
        }

        /// Asks the service to stop; `poll` reports `Event::Stopped` when it has.
        pub fn stop(&mut self) {
            let _ = android::command(r#"{"action":"stop"}"#);
        }

        /// Whether the service is believed to be running.
        pub fn active(&self) -> bool {
            self.running
        }

        /// The service's status JSON, briefly cached.
        fn snapshot(&mut self) -> Option<String> {
            if let Some((at, text)) = &self.cache {
                if at.elapsed() < SNAPSHOT_CACHE {
                    return Some(text.clone());
                }
            }
            let text = android::snapshot().ok()?;
            self.cache = Some((Instant::now(), text.clone()));
            Some(text)
        }

        /// Translates the service snapshot into the shared events.
        pub fn poll(&mut self) -> Vec<Event> {
            let Some(text) = self.snapshot() else {
                return Vec::new();
            };
            let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
                return Vec::new();
            };
            let status = value["status"].as_str().unwrap_or("stopped");
            if status == "stopped" {
                // Right after a start the service still reports the previous
                // run; only believe "stopped" once it was seen running, or
                // once the start grace has passed.
                let settled = self.saw_active
                    || self.started_at.is_none_or(|at| at.elapsed() >= START_GRACE);
                if self.running && settled {
                    self.running = false;
                    self.saw_active = false;
                    self.started_at = None;
                    return vec![Event::Stopped];
                }
                return Vec::new();
            }
            // The service outlives the activity: adopt it when the screen
            // reopens on a bridge that is still running.
            self.running = true;
            self.saw_active = true;
            let mut events = Vec::new();
            if status == "error" {
                events.push(Event::Error(
                    value["error"].as_str().unwrap_or("Bridge error").to_string(),
                ));
            }
            // The invitation determines the actual service; follow the
            // resolved preset while joining, as the old activity did.
            if status == "running" && value["role"].as_str() == Some("join") {
                let preset = match (
                    value["preset"].as_str().unwrap_or("generic"),
                    value["protocol"].as_str().unwrap_or(""),
                ) {
                    ("hytale", _) => JoinPreset::Hytale,
                    ("minecraft", "tcp") => JoinPreset::MinecraftJava,
                    ("minecraft", _) => JoinPreset::MinecraftBedrock,
                    ("terraria", _) => JoinPreset::Terraria,
                    _ => JoinPreset::Generic,
                };
                if self.last_preset != Some(preset) {
                    self.last_preset = Some(preset);
                    events.push(Event::DetectedPreset(preset));
                }
            }
            let invite = value["invite"]
                .as_str()
                .filter(|text| !text.is_empty())
                .or_else(|| value["result"].as_str().filter(|text| !text.is_empty()))
                .unwrap_or("");
            if !invite.is_empty() && invite != self.last_invite {
                self.last_invite = invite.to_string();
                events.push(Event::Ready {
                    code: invite.to_string(),
                    details: details(&value),
                });
            }
            events.push(Event::Stats(Box::new(stats(&value))));
            events
        }
    }

    /// The number list in a snapshot field.
    fn numbers(value: &serde_json::Value, key: &str) -> Vec<u16> {
        value[key]
            .as_array()
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_u64().and_then(|port| u16::try_from(port).ok()))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Maps the service's camelCase status onto the shared stats type.
    fn stats(value: &serde_json::Value) -> TunnelStats {
        let probes = value["servicePorts"]
            .as_array()
            .map(|items| {
                items
                    .iter()
                    .map(|item| ServiceProbe {
                        port: item["port"].as_u64().unwrap_or(0) as u16,
                        protocol: item["protocol"].as_str().unwrap_or_default().to_string(),
                        status: item["status"].as_str().unwrap_or_default().to_string(),
                    })
                    .collect()
            })
            .unwrap_or_default();
        let mut local_ports = numbers(value, "localPorts");
        if local_ports.is_empty() {
            if let Some(port) = value["localPort"].as_u64().and_then(|port| u16::try_from(port).ok()) {
                local_ports.push(port);
            }
        }
        TunnelStats {
            phase: value["phase"]
                .as_str()
                .or(value["status"].as_str())
                .unwrap_or_default()
                .to_string(),
            last_error: value["lastError"].as_str().unwrap_or_default().to_string(),
            retry_attempt: value["retryAttempt"].as_u64().unwrap_or(0) as u32,
            retry_seconds: value["retrySeconds"].as_u64().unwrap_or(0) as u32,
            last_connected_unix: value["lastConnectedUnix"].as_i64().unwrap_or(0),
            service_status: value["serviceStatus"].as_str().unwrap_or_default().to_string(),
            service_ports: probes,
            local_port_policy: value["localPortPolicy"].as_str().unwrap_or_default().to_string(),
            mode: value["role"].as_str().unwrap_or_default().to_string(),
            protocol: value["protocol"].as_str().unwrap_or_default().to_string(),
            target_ip: value["target"].as_str().unwrap_or_default().to_string(),
            remote_port: value["port"].as_u64().unwrap_or(0) as u16,
            remote_ports: numbers(value, "ports"),
            local_ports,
            tunnel_tx_bytes: value["txBytes"].as_u64().unwrap_or(0),
            tunnel_rx_bytes: value["rxBytes"].as_u64().unwrap_or(0),
            tunnel_tx_packets: value["txPackets"].as_u64().unwrap_or(0),
            tunnel_rx_packets: value["rxPackets"].as_u64().unwrap_or(0),
            active_flows: value["activeFlows"].as_i64().unwrap_or(0),
            uptime_seconds: value["uptimeSeconds"].as_i64().unwrap_or(0),
            path: value["path"].as_str().unwrap_or_default().to_string(),
            direct_endpoint: value["endpoint"].as_str().unwrap_or_default().to_string(),
            derp_region: value["region"].as_str().unwrap_or_default().to_string(),
            latency_ms: value["latencyMs"].as_f64().unwrap_or(0.0),
            ..TunnelStats::default()
        }
    }

    /// The one-line summary under the share code.
    fn details(value: &serde_json::Value) -> String {
        let mut parts = Vec::new();
        match value["role"].as_str() {
            Some("host") => parts.push("Hosting".to_string()),
            Some("join") => parts.push("Joining".to_string()),
            _ => {}
        }
        if let Some(protocol) = value["protocol"].as_str().filter(|text| !text.is_empty()) {
            parts.push(protocol.to_uppercase());
        }
        let local_ports = numbers(value, "localPorts");
        if !local_ports.is_empty() {
            parts.push(format!("local ports {}", ports::csv(&local_ports)));
        }
        parts.join(" | ")
    }
}
