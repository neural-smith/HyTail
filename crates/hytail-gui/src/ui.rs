//! The shared HyTail interface.
//!
//! One CPUI screen runs on the desktop window and on the Android activity.
//! It only talks to the bridge through [`Session`], so nothing here is
//! platform-specific.
//!
//! The screen is built from three pieces:
//! - [`Form`]: what the user is asking for,
//! - [`Bridge`]: where that request is in its lifecycle,
//! - [`Status`]: what the bridge last reported.
use std::time::Duration;

use cpui::{FillRule, Path, Ui};
use hytail_core::{
    generic::Protocol,
    invite,
    join_detect::{self, JoinPreset},
    model::{Event, TunnelStats, Work},
    ports,
};

use crate::session::Session;

// ---------------------------------------------------------------------------
// The form: everything the user edits
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Host,
    Join,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Preset {
    Generic,
    Hytale,
    Minecraft,
    Terraria,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MinecraftEdition {
    Java,
    Bedrock,
}

impl MinecraftEdition {
    fn port(self) -> u16 {
        match self {
            Self::Java => 25565,
            Self::Bedrock => 19132,
        }
    }
    fn protocol(self) -> Protocol {
        match self {
            Self::Java => Protocol::Tcp,
            Self::Bedrock => Protocol::Both,
        }
    }
}

struct Form {
    side: Side,
    preset: Preset,
    edition: MinecraftEdition,
    protocol: Protocol,
    port: String,
    target: String,
    label: String,
    input: String,
    local_port: String,
}

impl Default for Form {
    fn default() -> Self {
        Self {
            side: Side::Host,
            preset: Preset::Generic,
            edition: MinecraftEdition::Java,
            protocol: Protocol::Tcp,
            port: "25565".into(),
            target: "127.0.0.1".into(),
            label: "My service".into(),
            input: String::new(),
            local_port: String::new(),
        }
    }
}

impl Form {
    /// Switches preset and resets the fields that belonged to the old one.
    /// Returns whether the preset changed.
    fn choose_preset(&mut self, preset: Preset) -> bool {
        if self.preset == preset {
            return false;
        }
        self.preset = preset;
        if self.side == Side::Host {
            self.input.clear();
        }
        match preset {
            Preset::Minecraft => {
                self.port = "25565".into();
                self.protocol = Protocol::Tcp;
                self.label = "Minecraft Java".into();
            }
            Preset::Terraria => {
                self.port = "7777".into();
                self.protocol = Protocol::Tcp;
                self.label = "Terraria".into();
            }
            _ => {}
        }
        true
    }

    fn select_join_preset(&mut self, detected: JoinPreset) {
        // Preserve the pasted invitation; the invitation determines the
        // joining service and ports.
        self.preset = match detected {
            JoinPreset::Hytale => Preset::Hytale,
            JoinPreset::MinecraftJava => {
                self.edition = MinecraftEdition::Java;
                Preset::Minecraft
            }
            JoinPreset::MinecraftBedrock => {
                self.edition = MinecraftEdition::Bedrock;
                Preset::Minecraft
            }
            JoinPreset::Terraria => Preset::Terraria,
            JoinPreset::Generic => Preset::Generic,
        };
    }

    /// A bridge invitation pasted into a Host field selects Join.
    fn recognize_join_input(&mut self) {
        if let Ok(Some(preset)) = join_detect::classify(&self.input) {
            self.side = Side::Join;
            self.select_join_preset(preset);
        }
    }

    fn preferred_port(&self) -> Result<Option<Vec<u16>>, String> {
        if self.local_port.trim().is_empty() {
            return Ok(None);
        }
        Ok(Some(ports::parse(&self.local_port)?))
    }

    fn default_port(&self) -> Option<u16> {
        match self.preset {
            Preset::Minecraft => Some(self.edition.port()),
            Preset::Terraria => Some(7777),
            _ => None,
        }
    }

    /// Turns the form into a bridge request, validating it first.
    fn request(&self) -> Result<Work, String> {
        match (self.side, self.preset) {
            (Side::Host, Preset::Hytale) => {
                let game = invite::decode_hytale(&self.input)?;
                invite::validate_expiry(&game)?;
                let port = invite::choose_port(&game)?;
                Ok(Work::HostHytale { original: game, port })
            }
            (Side::Join, Preset::Hytale) => Ok(Work::JoinCode {
                input: self.input.trim().into(),
                preset: "auto".into(),
                local_port: self.preferred_port()?,
            }),
            (Side::Host, Preset::Generic | Preset::Minecraft | Preset::Terraria) => {
                let ports = ports::parse(&self.port)?;
                let ip = self.target.trim().parse().map_err(|_| "Target must be an IPv4 address")?;
                let (protocol, name, preset) = match self.preset {
                    Preset::Minecraft => (
                        self.edition.protocol(),
                        format!(
                            "Minecraft {}",
                            match self.edition {
                                MinecraftEdition::Java => "Java",
                                MinecraftEdition::Bedrock => "Bedrock",
                            }
                        ),
                        "minecraft",
                    ),
                    Preset::Terraria => (Protocol::Tcp, "Terraria".to_string(), "terraria"),
                    Preset::Generic => (self.protocol, self.label.trim().to_string(), "generic"),
                    Preset::Hytale => unreachable!(),
                };
                if name.is_empty() || name.len() > 120 {
                    return Err("Enter a service name (1-120 characters)".into());
                }
                Ok(Work::HostGeneric { name, preset: preset.into(), protocol, ports, target: ip })
            }
            (Side::Join, Preset::Generic | Preset::Minecraft | Preset::Terraria) => {
                Ok(Work::JoinCode {
                    input: self.input.trim().into(),
                    preset: "auto".into(),
                    local_port: self.preferred_port()?,
                })
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Bridge lifecycle
// ---------------------------------------------------------------------------

/// Where the current request is. The controls follow this, not guesses about
/// the service.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Bridge {
    /// Nothing requested.
    #[default]
    Idle,
    /// Handed to the bridge; waiting for its first report.
    Starting,
    /// The bridge is up.
    Running,
    /// Stop requested; waiting for the bridge to end.
    Stopping,
}

impl Bridge {
    fn busy(self) -> bool {
        self != Self::Idle
    }
}

/// What the bridge last reported, plus the line shown next to the button.
struct Status {
    line: String,
    is_error: bool,
    details: String,
    output: String,
    stats: TunnelStats,
}

impl Default for Status {
    fn default() -> Self {
        Self {
            line: "Ready".into(),
            is_error: false,
            details: String::new(),
            output: String::new(),
            stats: TunnelStats::default(),
        }
    }
}

impl Status {
    /// Forgets the last run: invite, details and counters.
    fn reset(&mut self) {
        self.details.clear();
        self.output.clear();
        self.stats = TunnelStats::default();
    }
}

// ---------------------------------------------------------------------------
// The app
// ---------------------------------------------------------------------------

/// The one HyTail interface.
pub struct App {
    form: Form,
    bridge: Bridge,
    status: Status,
    session: Session,
    /// A clipboard shortcut was handled this frame; CPUI may build it twice.
    clipboard_handled: bool,
}

impl Default for App {
    fn default() -> Self {
        Self {
            form: Form::default(),
            bridge: Bridge::Idle,
            status: Status::default(),
            session: Session::default(),
            clipboard_handled: false,
        }
    }
}

impl App {
    /// Validates the form and hands the request to the bridge. The controls
    /// switch to "Starting..." before any bridge work happens.
    fn start(&mut self) {
        if self.bridge.busy() {
            return;
        }
        let work = match self.form.request() {
            Ok(work) => work,
            Err(error) => {
                self.status.line = error;
                self.status.is_error = true;
                return;
            }
        };
        match self.session.start(work) {
            Ok(()) => {
                self.status.reset();
                self.status.line = "Connecting...".into();
                self.status.is_error = false;
                self.bridge = Bridge::Starting;
            }
            Err(error) => {
                self.status.line = error;
                self.status.is_error = true;
            }
        }
    }

    /// Asks the bridge to stop. The controls switch to "Stopping..." at once;
    /// the final `Event::Stopped` brings them back to idle.
    fn stop(&mut self) {
        if !self.bridge.busy() {
            return;
        }
        self.session.stop();
        self.status.line = "Stopping...".into();
        self.bridge = Bridge::Stopping;
    }

    /// Folds everything the bridge reported into the screen state.
    fn receive(&mut self) {
        for event in self.session.poll() {
            match event {
                Event::DetectedPreset(preset) => self.form.select_join_preset(preset),
                Event::Ready { code, details } => {
                    self.status.output = code;
                    self.status.details = details;
                    self.status.line = if self.form.side == Side::Join {
                        "Local endpoint reserved; connecting...".into()
                    } else {
                        "Hosting bridge".into()
                    };
                    self.bridge = Bridge::Running;
                }
                Event::Error(error) => {
                    self.status.line = error;
                    self.status.is_error = true;
                }
                Event::Stats(stats) => {
                    let stats = *stats;
                    if !self.status.is_error {
                        self.status.line = match stats.phase.as_str() {
                            "connecting" => "Local ports reserved; connecting to peer...".into(),
                            "reconnecting" => format!(
                                "Reconnecting (attempt {}, next retry {}s)",
                                stats.retry_attempt, stats.retry_seconds
                            ),
                            "online" => "Bridge online".into(),
                            "hosting" => "Hosting bridge".into(),
                            "stopped" => "Stopped".into(),
                            _ => self.status.line.clone(),
                        };
                    }
                    // The Android service outlives the activity: adopt it when
                    // the screen reopens on a bridge that is still running.
                    if self.bridge == Bridge::Idle
                        && matches!(
                            stats.phase.as_str(),
                            "connecting" | "reconnecting" | "online" | "hosting"
                        )
                    {
                        self.bridge = Bridge::Running;
                    }
                    self.status.stats = stats;
                }
                Event::Stopped => {
                    self.bridge = Bridge::Idle;
                    // The invite and counters belong to the closed tunnel.
                    self.status.reset();
                    if !self.status.is_error {
                        self.status.line = "Stopped".into();
                    }
                }
            }
        }
    }

    fn status_color(&self, ui: &Ui<'_>) -> cpui::Color {
        let theme = ui.theme();
        if self.status.is_error {
            theme.danger
        } else if self.bridge == Bridge::Stopping || self.status.stats.phase == "reconnecting" {
            theme.warning
        } else if matches!(self.status.stats.phase.as_str(), "online" | "hosting") {
            theme.success
        } else {
            theme.muted_foreground
        }
    }

    // -- views, in display order ---------------------------------------------

    fn header(&mut self, ui: &mut Ui<'_>) {
        let accent = ui.theme().accent;
        ui.row().w_fill().items_center().children(|ui| {
            ui.heading("HyTail").text_color(accent);
            ui.spacer();
            if ui.button("Diagnostics").small().clicked() {
                ui.open_dialog("diagnostics");
            }
        });
        ui.text("Private connections through Tailcat - no router configuration").muted();
        ui.separator();
    }

    fn form_view(&mut self, ui: &mut Ui<'_>, locked: bool) {
        ui.column().w_fill().gap(8).disabled(locked).children(|ui| {
            ui.flow().gap(6).children(|ui| {
                for (preset, name) in [
                    (Preset::Generic, "Generic bridge"),
                    (Preset::Hytale, "Hytale"),
                    (Preset::Minecraft, "Minecraft"),
                    (Preset::Terraria, "Terraria"),
                ] {
                    let button = ui.button(name);
                    let button = if self.form.preset == preset { button.primary() } else { button.outline() };
                    if button.clicked() && self.form.choose_preset(preset) {
                        self.status = Status::default();
                    }
                }
            });
            ui.segmented(&mut self.form.side).children(|group| {
                group.item(Side::Host, "Host");
                group.item(Side::Join, "Join");
            });
            if self.form.preset == Preset::Minecraft && self.form.side == Side::Host {
                self.edition_fields(ui);
            }
            if self.form.side == Side::Host && self.form.preset != Preset::Hytale {
                self.host_fields(ui);
            } else {
                self.paste_fields(ui);
            }
        });
    }

    fn edition_fields(&mut self, ui: &mut Ui<'_>) {
        ui.text("Minecraft edition");
        let before = self.form.edition;
        ui.select(
            &mut self.form.edition,
            &[
                (MinecraftEdition::Java, "Java (TCP / 25565)"),
                (MinecraftEdition::Bedrock, "Bedrock (TCP + UDP / 19132)"),
            ],
        );
        if before != self.form.edition {
            self.form.port = self.form.edition.port().to_string();
        }
        if self.form.edition == MinecraftEdition::Bedrock {
            ui.text(
                "Bedrock NetherNet may negotiate extra UDP ports; this preset only bridges the selected TCP+UDP port.",
            )
            .muted()
            .text_sm();
        }
    }

    fn host_fields(&mut self, ui: &mut Ui<'_>) {
        if self.form.preset == Preset::Generic {
            ui.text("Service name");
            let before = snapshot_for_shortcut(ui, &self.form.label);
            let input = ui.text_input(&mut self.form.label).response();
            text_extras(ui, &input, before.as_deref(), &self.form.label, &mut self.clipboard_handled);
            ui.text("Protocol");
            ui.select(
                &mut self.form.protocol,
                &[(Protocol::Tcp, "TCP"), (Protocol::Udp, "UDP"), (Protocol::Both, "TCP + UDP")],
            );
        }
        ui.text("Service ports");
        ui.row().w_fill().gap(8).children(|ui| {
            let before = snapshot_for_shortcut(ui, &self.form.port);
            let input = ui.text_input(&mut self.form.port).response();
            text_extras(ui, &input, before.as_deref(), &self.form.port, &mut self.clipboard_handled);
            if let Some(default_port) = self.form.default_port()
                && ui.button("Use default").small().clicked()
            {
                self.form.port = default_port.to_string();
            }
        });
        ui.text("Examples: 25566, 25567 or 25566-25568 (max 32 ports)").muted().text_sm();
        ui.text("Destination IP on this computer");
        let before = snapshot_for_shortcut(ui, &self.form.target);
        let input = ui.text_input(&mut self.form.target).response();
        text_extras(ui, &input, before.as_deref(), &self.form.target, &mut self.clipboard_handled);
        ui.text("Use 127.0.0.1 or an assigned private IPv4. Only this exact service is exposed.")
            .muted()
            .text_sm();
    }

    fn paste_fields(&mut self, ui: &mut Ui<'_>) {
        let prompt = if self.form.side == Side::Join {
            "Paste a bridge invitation (type detected automatically)"
        } else {
            "Paste the original Hytale multiplayer code"
        };
        ui.text(prompt);
        let before = snapshot_for_shortcut(ui, &self.form.input);
        let input = ui
            .text_input(&mut self.form.input)
            .multiline(4)
            .mono()
            .placeholder("Paste your bridge invitation")
            .response();
        text_extras(ui, &input, before.as_deref(), &self.form.input, &mut self.clipboard_handled);
        if input.changed() {
            self.form.recognize_join_input();
        }
        if self.form.side == Side::Join {
            ui.text("Local ports (optional)");
            let before = snapshot_for_shortcut(ui, &self.form.local_port);
            let input = ui
                .text_input(&mut self.form.local_port)
                .placeholder("Automatic / start port / list")
                .response();
            text_extras(ui, &input, before.as_deref(), &self.form.local_port, &mut self.clipboard_handled);
        }
    }

    /// The start/stop control and the status line. Every state is visible
    /// immediately, before the bridge has answered.
    fn actions(&mut self, ui: &mut Ui<'_>) {
        let color = self.status_color(ui);
        ui.row().w_fill().gap(9).items_center().children(|ui| {
            match self.bridge {
                Bridge::Idle => {
                    let label = if self.form.side == Side::Host { "Start hosting" } else { "Connect" };
                    if ui.button(label).primary().clicked() {
                        self.start();
                    }
                }
                Bridge::Starting => {
                    ui.button("Starting...").loading(true);
                }
                Bridge::Running => {
                    if ui.button("Stop bridge").danger().clicked() {
                        self.stop();
                    }
                }
                Bridge::Stopping => {
                    if ui.button("Stopping...").loading(true).clicked() {
                        // A second press re-sends the stop request, in case the
                        // first intent was lost.
                        self.stop();
                    }
                }
            }
            ui.text(&self.status.line).text_color(color);
        });
    }

    fn feedback(&mut self, ui: &mut Ui<'_>) {
        let theme = ui.theme();
        let bridge_busy = self.bridge.busy();
        if !self.status.details.is_empty() {
            ui.text(&self.status.details).muted();
        }
        if self.status.stats.phase == "reconnecting" && !self.status.stats.last_error.is_empty() {
            ui.text(format_args!(
                "Transport unavailable: {}. Local ports remain reserved.",
                self.status.stats.last_error
            ))
            .text_color(theme.warning)
            .text_sm();
        }
        if self.form.side == Side::Host
            && bridge_busy
            && self.status.stats.service_status == "tcp-unreachable"
        {
            ui.text("Warning: the configured local TCP service is not listening. Start the game server or check its port.")
                .text_color(theme.danger);
        }
        if bridge_busy && !self.status.output.is_empty() {
            ui.text(format_args!(
                "Tunnel traffic: sent {} bytes / received {} bytes",
                self.status.stats.tunnel_tx_bytes, self.status.stats.tunnel_rx_bytes
            ));
            if self.status.stats.tunnel_tx_bytes > 0 && self.status.stats.tunnel_rx_bytes > 0 {
                ui.text("Bidirectional traffic confirmed").text_color(theme.success);
            }
        }
    }

    fn output_section(&mut self, ui: &mut Ui<'_>) {
        if self.status.output.is_empty() {
            return;
        }
        ui.separator();
        ui.row().w_fill().gap(8).items_center().children(|ui| {
            let title = match (self.form.side, self.form.preset) {
                (Side::Host, _) => "Share this private bridge code",
                (Side::Join, Preset::Hytale) => "Paste this into Hytale",
                (Side::Join, _) if self.status.details.contains("Hytale ->") => "Paste this into Hytale",
                (Side::Join, _) => "Connect to this address and port",
            };
            ui.text(title).font_bold();
            if ui.button("Copy").clicked() {
                crate::clipboard::write_text(ui, &self.status.output);
            }
        });
        ui.rich_text::<()>(|run| {
            run.code(self.status.output.as_str());
        })
        .selectable();
        ui.text("Keep HyTail open while using the connection. Treat share codes as secrets.")
            .muted()
            .text_sm();
    }

    fn footer(&mut self, ui: &mut Ui<'_>) {
        ui.separator();
        ui.row().w_fill().p(9).gap(4).items_center().children(|ui| {
            ui.text("MIT licensed | Built upon").text_sm().muted();
            if ui.button("Tailcat").link().small().clicked() {
                crate::platform::open_url("https://github.com/tailscale/tailcat");
            }
            ui.text("by").text_sm().muted();
            if ui.button("Tailscale").link().small().clicked() {
                crate::platform::open_url("https://tailscale.com");
            }
            heart(ui);
            ui.spacer();
            if ui.button("©").small().tooltip("About and third-party licenses").clicked() {
                ui.open_dialog("about");
            }
        });
    }

    fn diagnostics(&mut self, ui: &mut Ui<'_>) {
        let stats = self.status.stats.clone();
        let status = self.status.line.clone();
        ui.dialog("diagnostics").title("Tailcat diagnostics").children(|ui| {
            let accent = ui.theme().accent;
            // Android has no Escape key, and on a phone the dialog covers the
            // scrim. The content is long, so the close button stays at the top.
            ui.row().w_fill().justify_end().children(|ui| {
                if ui.button("Close").clicked() {
                    ui.close_dialog("diagnostics");
                }
            });
            ui.text("Network transport").font_bold().text_color(accent);
            line(ui, "State", status);
            line(ui, "Transport phase", stats.phase.clone());
            if stats.retry_attempt > 0 {
                line(
                    ui,
                    "Reconnect attempt",
                    format!("{} (retry after {}s)", stats.retry_attempt, stats.retry_seconds),
                );
            }
            if stats.last_connected_unix > 0 {
                line(ui, "Last connected (Unix)", stats.last_connected_unix.to_string());
            }
            if !stats.last_error.is_empty() {
                line(ui, "Latest transport error", stats.last_error.clone());
            }
            line(ui, "Role", stats.mode.clone());
            line(ui, "Protocol", stats.protocol.to_uppercase());
            line(ui, "Host-side target / join bind", stats.target_ip.clone());
            line(
                ui,
                "Remote service ports",
                if stats.remote_ports.is_empty() {
                    stats.remote_port.to_string()
                } else {
                    ports::csv(&stats.remote_ports)
                },
            );
            if !stats.local_ports.is_empty() {
                line(ui, "Local listening ports", ports::csv(&stats.local_ports));
                line(ui, "Port selection", stats.local_port_policy.clone());
            }
            line(ui, "Service availability", stats.service_status.clone());
            for probe in &stats.service_ports {
                line(
                    ui,
                    &format!("{} {}", probe.protocol.to_uppercase(), probe.port),
                    probe.status.clone(),
                );
            }
            line(ui, "Active TCP / UDP flows", stats.active_flows.to_string());
            line(ui, "Session uptime", format!("{} s", stats.uptime_seconds));
            ui.separator();
            ui.text("Path discovery (joining peer)").font_bold().text_color(accent);
            let path = match stats.path.as_str() {
                "direct" => "Direct UDP peer-to-peer",
                "derp" => "DERP relay",
                "unknown" | "" => "Not measured",
                other => other,
            };
            line(ui, "Connection method", path.into());
            if !stats.direct_endpoint.is_empty() {
                line(ui, "Direct endpoint", stats.direct_endpoint.clone());
            }
            if !stats.derp_region.is_empty() {
                line(ui, "DERP region", stats.derp_region.clone());
            }
            if stats.latency_ms > 0.0 {
                line(ui, "Discovery round-trip", format!("{:.1} ms", stats.latency_ms));
            }
            if !stats.path_error.is_empty() {
                line(ui, "Probe error", stats.path_error.clone());
            }
            if stats.mode == "host" {
                ui.text("The host can check local TCP listeners, but cannot prove UDP server availability or determine the remote client path.")
                    .muted();
            }
            ui.separator();
            ui.text("Forwarded traffic").font_bold().text_color(accent);
            line(
                ui,
                "Sent into tunnel",
                format!("{} bytes / {} operations", stats.tunnel_tx_bytes, stats.tunnel_tx_packets),
            );
            line(
                ui,
                "Received from tunnel",
                format!("{} bytes / {} operations", stats.tunnel_rx_bytes, stats.tunnel_rx_packets),
            );
            if stats.last_activity_unix != 0 {
                line(ui, "Last activity (Unix)", stats.last_activity_unix.to_string());
            }
            ui.text("UDP availability remains unverified until application-specific traffic receives a response. A direct path on the same PC does not prove NAT traversal. TCP counts are stream operations; UDP counts are datagrams. The displayed path is from the latest discovery probe.")
                .text_sm()
                .muted();
        });
    }

    fn about(&mut self, ui: &mut Ui<'_>) {
        ui.dialog("about").title("About HyTail").children(|ui| {
            let accent = ui.theme().accent;
            ui.heading("HyTail").text_color(accent);
            ui.text("By Lucas \"fptbb\" Oliveira and contributors");
            ui.text("Copyright © 2026 Lucas \"fptbb\" Oliveira");
            ui.separator();
            ui.text("HyTail is licensed under MIT.").muted();
            if ui.button("Tailcat · BSD-3-Clause").link().clicked() {
                crate::platform::open_url("https://github.com/tailscale/tailcat");
            }
            if ui.button("Third-party notices and dependency attribution").link().clicked() {
                crate::platform::open_url("https://github.com/neural-smith/HyTail/blob/main/THIRD_PARTY_LICENSES.md");
            }
            ui.text("Third-party components retain their own licenses.").text_sm().muted();
            ui.row().w_fill().justify_end().children(|ui| {
                if ui.button("Close").clicked() {
                    ui.close_dialog("about");
                }
            });
        });
    }

    fn main_screen(&mut self, ui: &mut Ui<'_>) {
        ui.scroll().w_fill().h_fill().p(18).gap(9).children(|ui| {
            self.header(ui);
            let locked = self.bridge.busy();
            self.form_view(ui, locked);
            self.actions(ui);
            self.feedback(ui);
            self.output_section(ui);
        });
    }
}

impl cpui::App for App {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        self.receive();
        self.main_screen(ui);
        self.footer(ui);
        self.diagnostics(ui);
        self.about(ui);
        if self.bridge.busy() {
            // Poll the bridge while it runs; it can change without user input.
            ui.request_repaint_after(Duration::from_millis(250));
        }
    }
}

/// Whether a shortcut with the command key (Control here, Command on Apple
/// platforms) and this character is in this frame's input.
fn command_chord(ui: &Ui<'_>, ch: char) -> bool {
    ui.input().shortcuts.iter().any(|shortcut| {
        shortcut.key == cpui::KeyCode::Char(ch)
            && (shortcut.mods.ctrl || shortcut.mods.cmd)
            && !shortcut.mods.alt
    })
}

fn has_paste(ui: &Ui<'_>) -> bool {
    command_chord(ui, 'v')
        || ui.input().shortcuts.iter().any(|shortcut| {
            shortcut.key == cpui::KeyCode::Named(cpui::Key::Insert)
                && shortcut.mods.shift
                && !shortcut.mods.ctrl
        })
}

fn has_copy(ui: &Ui<'_>) -> bool {
    command_chord(ui, 'c')
        || ui.input().shortcuts.iter().any(|shortcut| {
            shortcut.key == cpui::KeyCode::Named(cpui::Key::Insert)
                && shortcut.mods.ctrl
                && !shortcut.mods.shift
        })
}

fn has_cut(ui: &Ui<'_>) -> bool {
    command_chord(ui, 'x')
        || ui.input().shortcuts.iter().any(|shortcut| {
            shortcut.key == cpui::KeyCode::Named(cpui::Key::Delete)
                && shortcut.mods.shift
                && !shortcut.mods.ctrl
        })
}

/// Snapshots the field before its widget runs when this frame holds a Copy
/// or Cut shortcut, so a cut can be recovered after the editor deletes it.
fn snapshot_for_shortcut(ui: &Ui<'_>, value: &str) -> Option<String> {
    (has_copy(ui) || has_cut(ui)).then(|| value.to_owned())
}

/// The text removed between two versions of a field, if that is all that
/// changed: the common prefix and suffix around the deletion.
fn deleted_text(before: &str, after: &str) -> Option<String> {
    let (b, a) = (before.as_bytes(), after.as_bytes());
    let mut start = 0;
    while start < b.len() && start < a.len() && b[start] == a[start] {
        start += 1;
    }
    let (mut bend, mut aend) = (b.len(), a.len());
    while bend > start && aend > start && b[bend - 1] == a[aend - 1] {
        bend -= 1;
        aend -= 1;
    }
    (bend > start && before.is_char_boundary(start) && before.is_char_boundary(bend))
        .then(|| before[start..bend].to_owned())
}

/// Clipboard shortcuts with the native backend.
///
/// CPUI's own clipboard is X11-only on Linux, so under native Wayland its
/// Ctrl+V finds nothing and its Ctrl+C/X only reach the X11 selection. When
/// a paste/copy/cut shortcut arrives for the focused input, serve it from
/// the helper instead. `before` is the field snapshot from before the widget
/// ran, used to recover cut text.
fn clipboard_shortcuts(
    ui: &mut Ui<'_>,
    input: &cpui::Response,
    before: Option<&str>,
    value: &str,
    handled: &mut bool,
) {
    let paste = has_paste(ui);
    let copy = has_copy(ui);
    let cut = has_cut(ui);
    if !paste && !copy && !cut {
        *handled = false;
        return;
    }
    // The same shortcuts are still in the input when the frame is built a
    // second time; handle each press only once.
    if *handled || !input.focused() {
        return;
    }
    if paste && ui.clipboard_text().is_none()
        && let Some(text) = crate::clipboard::read_text(ui)
    {
        let range = ui
            .text_selection(input)
            .map(|selection| selection.range())
            .unwrap_or(0..0);
        ui.replace_text(input, range, &text);
        *handled = true;
        return;
    }
    if copy
        && let Some(range) = ui
            .text_selection(input)
            .map(|selection| selection.range())
            .filter(|range| !range.is_empty())
    {
        crate::clipboard::write_text(ui, &value[range]);
        *handled = true;
        return;
    }
    if cut
        && let Some(deleted) = before.and_then(|before| deleted_text(before, value))
    {
        crate::clipboard::write_text(ui, &deleted);
        *handled = true;
    }
}

/// The text input's own edit menu.
///
/// CPUI's built-in menu pastes through X11 on Linux, which cannot see the
/// Wayland clipboard, so on Linux the menu is replaced with one that uses the
/// same Wayland-aware helper as the shortcut fallback. The framework drops its
/// menu for a widget the app gives a context menu.
#[cfg(target_os = "linux")]
fn text_menu(ui: &mut Ui<'_>, input: &cpui::Response, value: &str) {
    ui.context_menu(input).children(|ui| {
        let range = ui.text_selection(input).map(|selection| selection.range());
        let selected = range.as_ref().is_some_and(|range| !range.is_empty());
        if ui.menu_item("Cut").disabled(!selected).clicked()
            && let Some(range) = range.clone()
        {
            let text = value[range.clone()].to_owned();
            crate::clipboard::write_text(ui, &text);
            ui.replace_text(input, range, "");
        }
        if ui.menu_item("Copy").disabled(!selected).clicked()
            && let Some(range) = range.clone()
        {
            let text = value[range].to_owned();
            crate::clipboard::write_text(ui, &text);
        }
        if ui.menu_item("Paste").clicked()
            && let Some(text) = crate::clipboard::read_text(ui)
        {
            let range = range.unwrap_or(value.len()..value.len());
            ui.replace_text(input, range, &text);
        }
        ui.menu_separator();
        if ui.menu_item("Select all").clicked() {
            ui.select_text(input, 0..value.len());
        }
    });
}

/// Extra handling for a text input on every platform: the clipboard
/// shortcuts, and on Linux the edit menu that pastes through the same path.
fn text_extras(
    ui: &mut Ui<'_>,
    input: &cpui::Response,
    before: Option<&str>,
    value: &str,
    handled: &mut bool,
) {
    clipboard_shortcuts(ui, input, before, value, handled);
    #[cfg(target_os = "linux")]
    text_menu(ui, input, value);
    #[cfg(not(target_os = "linux"))]
    let _ = value;
}

/// One `key: value` row of the diagnostics dialog.
fn line(ui: &mut Ui<'_>, key: &str, value: String) {
    ui.row().w_fill().gap(4).children(|ui| {
        ui.text(format_args!("{key}:")).muted();
        ui.text(value);
    });
}

/// The little vector heart of the footer.
fn heart(ui: &mut Ui<'_>) {
    ui.canvas(17, 17).paint(|painter| {
        let pink = painter.theme().warning;
        let mut path = Path::new();
        path.move_to(8.5, 15.0)
            .quad_to(0.5, 8.5, 2.5, 4.0)
            .quad_to(4.0, 0.5, 8.5, 4.0)
            .quad_to(13.0, 0.5, 15.5, 4.0)
            .quad_to(16.5, 8.5, 8.5, 15.0)
            .close();
        painter.fill_path(&path, FillRule::NonZero, pink);
    });
}
