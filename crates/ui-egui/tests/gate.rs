//! The activation gate's rendering, from a test build: the shipped gate runs in a release
//! build only, so a test is the one place a development checkout draws it. Run with
//! `--ignored --nocapture` to also write `target/gate-snapshot.png`:
//!
//! ```sh
//! cargo test -p pdfcraft-ui-egui --test gate --ignored -- --nocapture
//! ```

use egui_kittest::Harness;
use pdfcraft_ui_egui::PdfCraftApp;

fn new_app() -> PdfCraftApp {
    use craft::host::{AppInfo, Host, Wake};
    use craft::platform::clipboard::{Clipboard, SystemClipboard};
    use craft::platform::open::FileIntake;
    use craft::platform::watch::FileWatch;
    let host = Host::builder(AppInfo { id: "pdfcraft", name: "PdfCraft", version: "test" }).build();
    let services = pdfcraft_ui_egui::AppServices::new(
        Wake::none(),
        Clipboard::new(SystemClipboard::new()),
        None,
        None,
        FileIntake::new(Wake::none()).0,
        FileWatch::new(Wake::none()).inline(),
    );
    PdfCraftApp::with_host(std::sync::Arc::new(host), services)
}

/// The gated screen draws its card inside the shell body: the title, both step labels, the
/// copy affordance and the primary action are all present, and the stored activation (this
/// machine's `~/.pdfcraft/.license.md`, when the test machine has one) would open the gate
/// before any of it draws — so the card is only asserted when the gate is actually up.
#[test]
#[ignore = "renders the shipped gate; also writes target/gate-snapshot.png with --nocapture"]
fn gate_screen_draws_its_card() {
    let ctx = egui::Context::default();
    PdfCraftApp::install_runtime(&ctx);
    // craft::install builds the font stack with a Panic policy for missing glyphs and rebuilds
    // it only when the definitions change: a policy set alone is ignored, while an added font
    // forces the rebuild and with it the policy — and on Windows the face draws the machine
    // code's Chinese words for real.
    ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
    #[cfg(target_os = "windows")]
    if let Ok(font) = std::fs::read("C:/Windows/Fonts/Deng.ttf") {
        ctx.add_font(egui::FontInsert::new(
            "cjk",
            egui::FontData::from_owned(font),
            vec![egui::InsertFontFamily { family: egui::FontFamily::Proportional, priority: egui::FontPriority::Highest }],
        ));
    }

    // The machine code's words are Chinese and the test build has no CJK face: tofu, not panic.
    ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
    let mut h = Harness::builder().with_size(egui::vec2(1440.0, 900.0)).with_max_steps(32).with_context(ctx).build_ui_state(
        |ui, app: &mut PdfCraftApp| {
            pdfcraft_ui_egui::activation_ui::gate_snapshot(app, ui);
        },
        new_app(),
    );
    h.run_steps(4);
    // A machine with a stored activation opens the gate before anything draws; the run is then
    // only meaningful on a machine without one (or with the license file moved aside).
    use egui_kittest::kittest::Queryable as _;
    let Some(title) = h.query_by_label("Activate PdfCraft") else {
        eprintln!("this machine has a stored activation: the gate did not draw, nothing to assert");
        return;
    };
    assert!(title.rect().width() > 0.0 && title.rect().height() > 0.0, "the title draws with a real rect");
    assert!(h.query_by_label("Machine code").is_some(), "step 1's label draws");
    assert!(h.query_by_label("Activation code").is_some(), "step 2's label draws");
    assert!(h.query_by_label("Copy").is_some(), "the copy affordance draws");
    assert!(h.query_by_label("Activate").is_some(), "the primary action draws");
    let image = h.render().expect("the gate renders");
    image.save("../../target/gate-snapshot.png").expect("the snapshot writes");
    eprintln!("wrote target/gate-snapshot.png ({} × {})", image.width(), image.height());
}
