//! The activation gate: the app does not run until this installation is activated.
//!
//! The owner requires each installation to be activated with a 4–6 word code derived from the
//! machine's hardware identifier (see `pdfcraft-activation`). Until a valid code is entered,
//! the shell renders only this screen — no tabs, no documents, no tools.
//!
//! The panel follows the suite's design language (the ZCode design system): a calm, dense,
//! centered column — no decorative fills, brand color only on the primary action, one field
//! per step, errors inline and small.

use pdfcraft_activation::ActivationError;

use crate::{PdfCraftApp, theme, widgets};

/// The activation state of one run. `activated` is the gate: the shell checks it before
/// rendering anything else.
#[derive(Default)]
pub struct Dialog {
    /// The hardware identifier, read once (it cannot change mid-run).
    machine_id: Option<String>,
    typed: String,
    error: Option<String>,
    /// Set to `true` when a valid activation code is verified. The shell gates on this.
    pub activated: bool,
}

impl Dialog {
    pub fn new() -> Self {
        match pdfcraft_activation::machine_id() {
            Ok(id) => Self { machine_id: Some(id), ..Default::default() },
            // Without a hardware identifier we cannot derive a code: the gate stays shut.
            Err(_) => Self::default(),
        }
    }
}

/// The two fields' fixed width: a narrow, calm column, not a stretched card.
const FIELD_WIDTH: f32 = 420.0;
/// The reserved error line's height: keeps the block the same height with or without an error.
const ERROR_LINE_HEIGHT: f32 = 16.0;
/// The block's natural height (logo through the button, with the error line reserved). It is
/// limited — the block is not stretched to the full panel height — and it is centred as a unit.
const BLOCK_HEIGHT: f32 = 400.0;

/// A `pasteboard` panel whose content is a `FIELD_WIDTH`-wide, `BLOCK_HEIGHT`-tall column centred
/// **both horizontally and vertically** in the panel. This egui version cannot place a compact
/// column vertically via its layout flags (a `TopDown` layout always pins to the top, and
/// `main_justify` *fills* the panel height instead of centring), so the column is centred by hand:
/// horizontally by `vertical_centered` + `set_width`, and vertically by pushing it down with a
/// top spacer of `(panel_height - BLOCK_HEIGHT) / 2`. The block stays a bounded `BLOCK_HEIGHT`,
/// never the full screen. `content` draws down the column.
fn centered(ui: &mut egui::Ui, fill: egui::Color32, content: impl FnOnce(&mut egui::Ui)) {
    egui::CentralPanel::default().frame(egui::Frame::NONE.fill(fill)).show(ui, |ui| {
        ui.vertical_centered(|ui| {
            ui.set_width(FIELD_WIDTH);
            let panel_height = ui.available_height();
            ui.add_space((panel_height - BLOCK_HEIGHT).max(0.0) / 2.0);
            content(ui);
        });
    });
}

/// A `FIELD_WIDTH` field box: `field` fill, 1px `border`, 6px corners, with symmetric vertical
/// padding so the row inside (a label + control, or the input's text) sits **centred vertically**,
/// not pinned to the top. Horizontal padding keeps the text in from the edges.
fn field_box(ui: &mut egui::Ui, t: &theme::Tokens, fill: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::NONE
        .fill(t.field)
        .stroke(egui::Stroke::new(1.0, t.border))
        .corner_radius(6.0)
        .inner_margin(egui::Margin::symmetric(12, 9))
        .show(ui, |ui| fill(ui));
}

/// Draws the fullscreen activation panel when the installation is not yet activated.
/// Returns `true` when the main UI should render (i.e. the installation is activated).
pub fn gate(app: &mut PdfCraftApp, ui: &mut egui::Ui) -> bool {
    if app.activation.activated {
        return true;
    }
    // Headless harness tests (kittest) render the real UI in a debug build with no install to
    // activate, and there is no single place to mark 500+ app constructions as test instances,
    // so a test run sets this once for the process. A release build compiles this branch out
    // entirely: an installed copy cannot be bypassed this way.
    #[cfg(debug_assertions)]
    if std::env::var_os("PDFCRAFT_ACTIVATION_BYPASS").as_deref() == Some(std::ffi::OsStr::new("1")) {
        return true;
    }
    let Some(id) = app.activation.machine_id.clone() else {
        // No hardware identifier: the gate stays shut — there is nothing the user could send.
        let t = theme::Tokens::get(ui.ctx());
        centered(ui, t.pasteboard, |ui| {
            ui.add_space(80.0);
            ui.label(egui::RichText::new(tl!("Activate PdfCraft")).font(theme::semibold(18.0)));
            ui.add_space(8.0);
            ui.label(egui::RichText::new(tl!("Cannot read a hardware identifier on this machine; activation is not possible.")).color(t.text_muted));
        });
        return false;
    };
    // Activated at some earlier run (the stored code matches this machine): open the gate.
    if pdfcraft_activation::status(&id).is_ok() {
        app.activation.activated = true;
        return true;
    }

    let machine_text = pdfcraft_activation::machine_code(&id).render();
    let t = theme::Tokens::get(ui.ctx());
    let error_ink = egui::Color32::from_rgb(0xC4, 0x3B, 0x38);
    let mut activate = false;

    centered(ui, t.pasteboard, |ui| {
        widgets::app_mark(ui, 40.0);
        ui.add_space(14.0);
        ui.label(egui::RichText::new(tl!("Activate PdfCraft")).font(theme::semibold(20.0)).color(t.text));
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new(tl!(
                "Activation is free: it only tells the author that this installation exists. The code stays on this machine until you send it yourself."
            ))
            .color(t.text_muted)
            .font(theme::regular(13.0)),
        );
        ui.add_space(24.0);

        // Step 1: the machine code to send, in a read-only field with a copy affordance.
        ui.label(egui::RichText::new(tl!("Your machine code — send it to the author:")).font(theme::regular(13.0)).color(t.text));
        ui.add_space(6.0);
        field_box(ui, &t, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(&machine_text).font(theme::regular(13.5)).color(t.text));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if widgets::ghost_button(ui, "copy", tl!("Copy machine code")).clicked() {
                        ui.ctx().copy_text(machine_text.clone());
                    }
                });
            });
        });
        ui.add_space(18.0);

        // Step 2: the activation code received back.
        ui.label(egui::RichText::new(tl!("Paste the activation code you received:")).font(theme::regular(13.0)).color(t.text));
        ui.add_space(6.0);
        field_box(ui, &t, |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut app.activation.typed)
                    .hint_text(tl!("four words joined by -"))
                    .font(theme::regular(13.5))
                    .desired_width(FIELD_WIDTH - 24.0)
                    .frame(egui::Frame::NONE),
            );
        });
        ui.add_space(10.0);
        // Reserve the error line's height whether or not there is an error, so the block height is
        // constant and the centring in `centered` does not shift when an error appears.
        ui.vertical_centered(|ui| {
            ui.set_width(FIELD_WIDTH);
            if let Some(error) = &app.activation.error {
                ui.label(egui::RichText::new(error).color(error_ink).font(theme::regular(12.5)));
            } else {
                ui.add_space(ERROR_LINE_HEIGHT);
            }
        });
        ui.add_space(8.0);
        if widgets::pill_button(ui, tl!("Activate"), true).clicked() {
            activate = true;
        }
    });

    if activate {
        app.activation.error = None;
        match pdfcraft_activation::activate(&id, &app.activation.typed) {
            Ok(code) => {
                app.activation.activated = true;
                app.notify(tl!("Activated. Thank you!"));
                log::info!("activation stored ({} words)", code.len());
            }
            Err(ActivationError::Write(path, error)) => {
                // The install directory is root-owned on Linux; the words are safe to quote
                // (they come from the 64-word table), so the exact command is shown.
                let code =
                    pdfcraft_activation::parse(&app.activation.typed).map(|c| c.render()).unwrap_or_else(|_| app.activation.typed.trim().to_owned());
                app.activation.error =
                    Some(crate::i18n::fmt(tl!("Couldn't write {path}: {error}"), &[("path", path.as_str()), ("error", error.as_str())]));
                app.notify(tl!("To store the activation, run this in a terminal and restart:"));
                app.notify(format!(
                    "sudo mkdir -p \"$(dirname '{path}')\" && printf '%s\\n' '{code}' | sudo tee '{path}' >/dev/null",
                    path = path,
                    code = code
                ));
            }
            Err(ActivationError::BadWord { word, .. }) => {
                app.activation.error = Some(crate::i18n::fmt(tl!("That word is not in the table: {word}"), &[("word", &word)]));
            }
            Err(ActivationError::WrongLength { expected, got }) => {
                app.activation.error = Some(crate::i18n::fmt(
                    tl!("A code has {expected} words, this one has {got}."),
                    &[("expected", &expected.to_string()), ("got", &got.to_string())],
                ));
            }
            Err(ActivationError::Mismatch) => {
                app.activation.error = Some(tl!("The activation code does not match this machine.").to_owned());
            }
            Err(e) => app.activation.error = Some(e.to_string()),
        }
    }

    app.activation.activated
}
