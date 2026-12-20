//! P0 spike: prove CPUI builds here and covers the widgets the HyTail port
//! needs. Temporary; removed once the shared UI exists.
use cpui::{App, Color, Options, Rect, Theme, Ui};
use std::time::Duration;

#[derive(Default)]
struct Spike {
    name: String,
    port: String,
    protocol: usize,
    side: usize,
}

impl App for Spike {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        ui.heading("HyTail CPUI spike");
        ui.text("Widgets needed by the port").muted();
        ui.scroll().h_fill().gap(12).children(|ui| {
            ui.row().w_fill().gap(8).children(|ui| {
                ui.text_input(&mut self.name).placeholder("Service name");
                ui.text_input(&mut self.port).placeholder("Ports");
            });
            ui.select(&mut self.protocol, &[(0, "TCP"), (1, "UDP"), (2, "TCP + UDP")]);
            ui.segmented(&mut self.side).children(|group| {
                group.item(0, "Host");
                group.item(1, "Join");
            });
            ui.row().w_fill().gap(8).children(|ui| {
                if ui.button("Start").primary().clicked() {
                    ui.toast("Started");
                }
                if ui.button("Diagnostics").clicked() {
                    ui.open_dialog("diagnostics");
                }
                if ui.button("Copy").clicked() {
                    ui.copy_text(self.name.clone());
                }
                ui.spacer();
                ui.button("Quit").small().clicked().then(|| ui.quit());
            });
            ui.dialog("diagnostics").children(|ui| {
                ui.text("Diagnostics line").text_color(Color::hex(0xf5c2e7));
                ui.separator();
                ui.text("More data").mono();
            });
            ui.canvas(160, 20).paint(|p| {
                let accent = p.theme().accent;
                p.rounded(Rect::new(0.0, 5.0, 140.0, 10.0), 5.0, accent);
            });
            ui.text(format_args!("Repainting every 250 ms: {}", self.name));
            ui.request_repaint_after(Duration::from_millis(250));
        });
    }
}

fn main() -> Result<(), cpui::Error> {
    let theme = Theme::dark().with_accent(Color::hex(0x74c7ec));
    cpui::run(
        Options::new("HyTail spike")
            .size(690, 540)
            .min_size(520, 410)
            .theme(theme),
        Spike::default(),
    )
}
