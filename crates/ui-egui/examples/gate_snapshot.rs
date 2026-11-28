//! Render the activation gate offscreen into a PNG, for design checks of the shipped gate
//! (the shell's gate runs in a release build only; this example calls the same drawing in
//! every profile):
//!
//! ```sh
//! cargo run -p pdfcraft-ui-egui --example gate_snapshot -- \
//!     --out ../../target/activation_gate.png --size 1440x900 [--lang en] [--system-font]
//! ```
//!
//! `--lang` picks the interface language (default `en`: the build embeds no catalogs without
//! `CRAFT_I18N_DIR`, so the interface text is English and the machine code is the one Chinese
//! part). The gate reads this machine's hardware identifier; with none, the render shows the
//! bare "cannot activate" screen instead.

use pdfcraft_ui_egui::{PdfCraftApp, fonts};
use std::sync::Arc;

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|at| args.get(at + 1)).cloned()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = arg(&args, "--out").unwrap_or_else(|| "activation_gate.png".to_owned());
    let size = arg(&args, "--size").unwrap_or_else(|| "1440x900".to_owned());
    let (width, height) = size.split_once('x').map_or((1440.0, 900.0), |(w, h)| (w.parse().unwrap_or(1440.0), h.parse().unwrap_or(900.0)));
    let lang = arg(&args, "--lang").unwrap_or_else(|| "en".to_owned());

    use craft::host::{AppInfo, Host, Wake};
    use craft::platform::clipboard::{Clipboard, SystemClipboard};
    use craft::platform::open::FileIntake;
    use craft::platform::watch::FileWatch;
    let host = Host::builder(AppInfo { id: "pdfcraft", name: "PdfCraft", version: "snapshot" }).build();
    let services = pdfcraft_ui_egui::AppServices::new(
        Wake::none(),
        Clipboard::new(SystemClipboard::new()),
        None,
        None,
        FileIntake::new(Wake::none()).0,
        FileWatch::new(Wake::none()).inline(),
    );
    let mut app = PdfCraftApp::with_host(std::sync::Arc::new(host), services);
    app.set_option(&egui::Context::default(), "language", &lang).expect("the language registers");

    let ctx = egui::Context::default();
    // The tofu policy must be set before the runtime installs: `craft::install` builds the
    // font stack right away, and a later policy change does not rebuild an existing stack.
    ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
    // The runtime serves the font stack given at install for every pass, so anything set on
    // the context separately is replaced. The machine code is words of the activation table,
    // which is Chinese: `--system-font` picks the Chinese interface stack (`ui_fonts(zh-hans)`,
    // whose faces draw CJK) instead of the English one, whatever catalogs are embedded.
    let cjk = arg(&args, "--system-font").is_some();
    let lang = pdfcraft_ui_egui::i18n::Lang::from_code(if cjk { "zh-hans" } else { &lang }).unwrap_or(pdfcraft_ui_egui::i18n::Lang::EN);
    let spec = craft::ui::InstallSpec::new(craft::host::target::ShellInfo::default(), Arc::new(craft::window::system::NoWindows));
    craft::ui::shell::embed::install(&ctx, spec, &pdfcraft_ui_egui::fonts::ui_fonts(lang)).expect("the runtime installs on a fresh context");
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

    // The machine code's words are Chinese; without a CJK face in the stack (a dev checkout
    // embeds none and the language is English) they render as tofu instead of panicking.
    ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
    let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(width, height)).with_max_steps(64).with_context(ctx.clone()).build_ui_state(
        |ui, app: &mut PdfCraftApp| {
            pdfcraft_ui_egui::activation_ui::gate_snapshot(app, ui);
        },
        app,
    );
    h.run_steps(4);
    let image = h.render().expect("the gate renders");
    image.save(&out).expect("the gate PNG writes");
    println!("{out} ({} × {}, interface language {})", width, height, lang.code());
}
