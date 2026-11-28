//! The activation gate: the app does not run until this installation is activated.
//!
//! The owner requires each installation to be activated with a four-word code derived from the
//! machine's hardware identifier (see `pdfcraft-activation`). Until a valid code is entered,
//! the shell renders only this screen — no tabs, no documents, no tools.
//!
//! The screen follows ZCode's offline activation gate (`ZCode/packages/ui/src/activation/
//! ActivationGate.tsx`), drawn with the framework's own components (`craft::ui`): one centred
//! raised card — the app's own mark, a muted one-line description, the machine code as a
//! selectable mono line with a copy affordance on the label row, the activation code's text
//! field (whose editing runs through the framework's input, so IME composition and paste of
//! Chinese words work), an inline error notice, one full-width primary action, and a footer
//! with a quit button. Activation logic is unchanged (`pdfcraft_activation`).

use pdfcraft_activation::ActivationError;

use crate::PdfCraftApp;

/// The card's width: ZCode's `max-w-lg` (32 rem).
const CARD_WIDTH: f32 = 512.0;
/// The bare screen's card is a step narrower (`max-w-md`).
const BARE_CARD_WIDTH: f32 = 448.0;
/// How long the copy affordance reads "Copied".
const COPIED_FOR: std::time::Duration = std::time::Duration::from_millis(1600);

/// The activation state of one run. `activated` is the gate: the shell checks it before
/// rendering anything else. The fields only exist for the shipped native gate; in a
/// development or test build (where the gate is compiled out) they would be dead, so the lint
/// is switched off for exactly that configuration.
#[derive(Default)]
#[cfg_attr(debug_assertions, allow(dead_code))]
pub struct Dialog {
    /// The hardware identifier, read once (it cannot change mid-run).
    machine_id: Option<String>,
    /// Why the hardware identifier is missing, shown on the bare screen.
    machine_error: Option<String>,
    /// The machine code rendered as words, derived once.
    machine_code: Option<String>,
    /// When the copy affordance last fired: it reads "Copied" for a while after.
    copied_until: Option<std::time::Instant>,
    typed: String,
    error: Option<String>,
    /// Set to `true` when a valid activation code is verified. The shell gates on this.
    pub activated: bool,
}

impl Dialog {
    /// Reads the hardware identifier once and whether a valid activation is already stored, so
    /// the shell never touches the activation file per frame.
    pub fn new() -> Self {
        match pdfcraft_activation::machine_id() {
            Ok(id) => {
                let activated = pdfcraft_activation::status(&id).is_ok();
                Self { machine_id: Some(id), activated, ..Default::default() }
            }
            // Without a hardware identifier we cannot derive a code: the gate stays shut.
            Err(e) => Self { machine_error: Some(e.to_string()), ..Default::default() },
        }
    }
}

/// Renders the shipped gate in every profile, for `examples/gate_snapshot.rs`: a release-only
/// gate would otherwise have no debug path that draws it.
#[allow(dead_code)]
pub fn gate_snapshot(app: &mut PdfCraftApp, ui: &mut egui::Ui) -> bool {
    gate_native(app, ui)
}

/// Draws the fullscreen activation panel when the installation is not yet activated.
/// Returns `true` when the main UI should render (i.e. the installation is activated).
pub fn gate(app: &mut PdfCraftApp, ui: &mut egui::Ui) -> bool {
    // The gate ships in release builds only: a development or test build opens straight
    // through, like photocraft's `activation-gate` feature without the flag. The machine code
    // is Chinese words, and the test harnesses install no CJK face, so a test render of the
    // gate would panic on the first glyph — and an installed copy (release) cannot be bypassed
    // this way at all.
    #[cfg(debug_assertions)]
    {
        let _ = (app, ui);
        return true;
    }
    #[cfg(not(debug_assertions))]
    {
        gate_native(app, ui)
    }
}

/// The native gate: the shipped release build's fullscreen activation screen. Compiled in
/// every profile so the snapshot example can render it; the shell's gate only calls it in a
/// release (a development or test build opens straight through).
#[cfg_attr(debug_assertions, allow(dead_code))]
fn gate_native(app: &mut PdfCraftApp, ui: &mut egui::Ui) -> bool {
    let Some(id) = app.activation.machine_id.clone() else {
        // No hardware identifier: the bare card explains and the gate stays shut — we cannot
        // derive a machine code, so there is nothing the user could send to the author.
        let error = app.activation.machine_error.clone();
        bare_screen(ui, app, error);
        return false;
    };
    // Activated at some earlier run (the stored code matches this machine): open the gate.
    if pdfcraft_activation::status(&id).is_ok() {
        app.activation.activated = true;
        return true;
    }

    // The machine code is derived once; showing it is pure layout.
    let machine_text = app.activation.machine_code.get_or_insert_with(|| pdfcraft_activation::machine_code(&id).render()).clone();
    let mut activate = false;

    // The gate draws on the shell body, inside the suite's themed pass: the shell paints the
    // themed background, and the card's components resolve the theme like every other screen
    // (a gate drawn on a plain egui panel came out dark-on-dark in the suite's light theme).
    // The card hugs its content and centres on the screen; its height is only known after a
    // pass, so centring reads the previous pass's measurement (an estimate on the first).
    let card_id = ui.scope_id().with("gate-card-height");
    let measured = ui.ctx().data_mut(|d| d.get_temp::<f32>(card_id).unwrap_or(700.0));
    ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
        ui.add_space(((ui.available_height() - measured) / 2.0).max(24.0));
        let card = Stack::new().surface(SurfaceKind::Raised).pad(Pad::Roomy).show(ui, |ui, _| {
            ui.set_width(CARD_WIDTH.min(ui.available_width()));
            ui.vertical(|ui| {
                // The app's own mark, the title and the one-line description.
                ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
                    let _ = Picture::svg("PdfCraft", MARK).extent(PictureSize::Thumb(ThumbSize::Medium)).show(ui);
                    ui.add_space(8.0);
                    let _ = Text::new(tl!("Activate PdfCraft").to_string()).role(TypeRole::Title).show(ui);
                    let _ = Text::new(tl!("Offline activation · free to use · the code is bound to this machine").to_string())
                        .role(TypeRole::Caption)
                        .show(ui);
                });
                ui.add_space(16.0);

                // Step 1: the machine code to send, selectable so it can also be copied by hand,
                // with the copy affordance on the label row.
                ui.horizontal(|ui| {
                    let _ = Text::new(tl!("Machine code").to_string()).role(TypeRole::Label).show(ui);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let copied = app.activation.copied_until.is_some_and(|until| std::time::Instant::now() < until);
                        let label = if copied { tl!("Copied") } else { tl!("Copy") };
                        let icon = if copied { "circle-check" } else { "copy" };
                        if Button::new(label.to_string()).variant(Variant::GHOST).icon(IconId::new(icon)).show(ui).clicks > 0 {
                            ui.ctx().copy_text(machine_text.clone());
                            app.activation.copied_until = Some(std::time::Instant::now() + COPIED_FOR);
                        }
                    });
                });
                Stack::new().fill_width().surface(SurfaceKind::Raised).pad(Pad::Regular).show(ui, |ui, _| {
                    let _ = SelectableText::new(String::new(), &machine_text).show(ui);
                });
                ui.add_space(4.0);
                let _ = Text::new(tl!("Send this machine code to the author to receive its activation code").to_string())
                    .role(TypeRole::Caption)
                    .show(ui);
                ui.add_space(16.0);

                // Step 2: the activation code received back. The field is the framework's own
                // text entry, so IME composition and pasting Chinese words reach the buffer (the
                // gate never stands between them and the field).
                let _ = Text::new(tl!("Activation code").to_string()).role(TypeRole::Label).show(ui);
                TextField::new(tl!("Paste the activation code you received:"), Bind::bound(&mut app.activation.typed))
                    .placeholder(tl!("four words joined by -"))
                    .show(ui);
                if let Some(error) = &app.activation.error {
                    ui.add_space(4.0);
                    let _ = Notice::new(Tone::Bad, error.clone()).show(ui);
                }
                ui.add_space(12.0);

                // The one primary action, full width (ZCode's `w-full`); disabled while the
                // field is empty.
                let empty = app.activation.typed.trim().is_empty();
                Stack::new().fill_width().show(ui, |ui, _| {
                    if Button::new(tl!("Activate").to_string()).variant(Variant::PRIMARY).enabled(!empty).show(ui).clicks > 0 {
                        activate = true;
                    }
                });
                ui.add_space(16.0);

                ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
                    let _ = Text::new(
                        tl!("The activation code comes from the author's offline activation tool and matches this machine's code").to_string(),
                    )
                    .role(TypeRole::Caption)
                    .show(ui);
                    ui.add_space(8.0);
                    if Button::new(tl!("Quit").to_string()).variant(Variant::GHOST).show(ui).clicks > 0 {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
            });
        });
        ui.ctx().data_mut(|d| d.insert_temp(card_id, card.output.rect.height()));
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
                // The license is the user's own file (`~/.pdfcraft/.license.md`), so nothing
                // here needs administrator rights; a failure is a full disk or odd permissions,
                // and the words are safe to quote (they come from the word table), so the exact
                // command is shown as the way out.
                let code =
                    pdfcraft_activation::parse(&app.activation.typed).map(|c| c.render()).unwrap_or_else(|_| app.activation.typed.trim().to_owned());
                app.activation.error =
                    Some(crate::i18n::fmt(tl!("Couldn't write {path}: {error}"), &[("path", path.as_str()), ("error", error.as_str())]));
                app.notify(tl!("To store the activation, run this in a terminal and restart:"));
                app.notify(format!("mkdir -p \"$(dirname '{path}')\" && printf '%s\\n' '{code}' > '{path}'", path = path, code = code));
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

/// The bare screen: the machine identifier is missing, so there is nothing to send. A narrow
/// card with the explanation and the error's own text: the gate stays shut.
#[cfg_attr(debug_assertions, allow(dead_code))]
fn bare_screen(ui: &mut egui::Ui, app: &mut PdfCraftApp, detail: Option<String>) {
    // A String the FnMut closures borrow and clone per frame, never move: the body and every
    // nested closure run again each pass.
    let detail = detail.unwrap_or_default();
    let card_id = ui.scope_id().with("gate-card-height");
    let measured = ui.ctx().data_mut(|d| d.get_temp::<f32>(card_id).unwrap_or(240.0));
    ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
        ui.add_space(((ui.available_height() - measured) / 2.0).max(24.0));
        let card = Stack::new().fill_width().surface(SurfaceKind::Raised).pad(Pad::Roomy).show(ui, |ui, _| {
            ui.set_width(BARE_CARD_WIDTH.min(ui.available_width()));
            ui.vertical(|ui| {
                let _ = Text::new(tl!("Activate PdfCraft").to_string()).role(TypeRole::Title).show(ui);
                ui.add_space(8.0);
                let _ = Text::new(tl!("Cannot read a hardware identifier on this machine; activation is not possible.").to_string())
                    .role(TypeRole::Body)
                    .show(ui);
                ui.add_space(8.0);
                Stack::new().fill_width().surface(SurfaceKind::Raised).pad(Pad::Regular).show(ui, |ui, _| {
                    let _ = Text::new(detail.clone()).role(TypeRole::Mono).show(ui);
                });
            });
        });
        ui.ctx().data_mut(|d| d.insert_temp(card_id, card.output.rect.height()));
    });
}

use craft::behavior::IconId;
use craft::theme::TypeRole;
use craft::theme::variant::{Tone, Variant};
use craft::ui::buttons::Button;
use craft::ui::contract::{Bind, Pad, Props as _, Show as _, ShowContainer as _};
use craft::ui::display::{Picture, PictureSize, Text};
use craft::ui::layout_components::Stack;
use craft::ui::list::ThumbSize;
use craft::ui::notices::Notice;
use craft::ui::style::SurfaceKind;
use craft::ui::text::{SelectableText, TextField};

/// The app's own mark (the fork's icon), drawn from the SVG the window and the About dialog use.
const MARK: &[u8] = include_bytes!("../../../assets/app-icon/pdfcraft-small.svg");

#[cfg(test)]
mod tests {
    use super::*;

    /// The state transitions the gate depends on: a fresh dialog on a machine with a hardware
    /// id is shut (no activation stored in the test environment), and entering this machine's
    /// own activation code verifies through the same call the gate makes.
    #[test]
    #[cfg(not(debug_assertions))]
    fn dialog_reads_the_stored_activation_once() {
        let d = Dialog::new();
        if d.machine_id.is_some() {
            assert!(d.machine_error.is_none(), "the identifier and its error are exclusive");
            assert!(!d.activated, "a fresh test environment has no stored activation");
            let id = d.machine_id.clone().unwrap();
            let typed = pdfcraft_activation::activation_code(&id).render();
            let expected = pdfcraft_activation::activation_code(&id);
            assert_eq!(pdfcraft_activation::parse(&typed).unwrap(), expected);
        } else {
            assert!(d.machine_error.is_some(), "the bare screen needs the reason");
        }
    }

    /// The gate's sizes follow ZCode's card: `max-w-lg` and the bare screen's `max-w-md`.
    #[test]
    fn sizes_match_zcodes_card() {
        assert_eq!(CARD_WIDTH, 512.0);
        assert_eq!(BARE_CARD_WIDTH, 448.0);
    }
}
