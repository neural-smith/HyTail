//! Diagnostic: what does the clipboard path return in this build context?
//! Run with `cargo run -p hytail-gui --example clipboard`.
use cpui::{App, Context, Offscreen, Theme, Ui};

struct Probe;

impl App for Probe {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        println!("cpui:  {:?}", ui.clipboard_text());
        println!("hyTail: {:?}", hytail_gui::clipboard::read_text(ui));
    }
}

fn main() -> Result<(), cpui::Error> {
    let mut target = Offscreen::new(320.0, 200.0, 1.0)?;
    let mut ctx = Context::new(Theme::dark());
    ctx.frame(&mut target, &mut Probe);
    Ok(())
}
