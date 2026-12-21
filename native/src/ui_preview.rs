//! Headless native software-rendering smoke test using only fictional data.
//! Set DADOPASS_RENDER_PREVIEW_DIR to export PNGs for visual review.
use crate::{AppWindow, VaultRow};
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, PlatformError, WindowAdapter};
use slint::{ComponentHandle, ModelRc, PhysicalSize, Rgb8Pixel, SharedString, VecModel};
use std::rc::Rc;

struct PreviewPlatform(Rc<MinimalSoftwareWindow>);
impl Platform for PreviewPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(self.0.clone())
    }
}
fn render(window: &MinimalSoftwareWindow, name: &str, width: u32, height: u32) {
    window.set_size(PhysicalSize::new(width, height));
    window.request_redraw();
    let mut buffer = vec![Rgb8Pixel::default(); (width * height) as usize];
    assert!(window.draw_if_needed(|renderer| {
        renderer.render(&mut buffer, width as usize);
    }));
    assert!(
        buffer.iter().any(|pixel| *pixel != buffer[0]),
        "{name}: blank frame"
    );
    if let Some(dir) = std::env::var_os("DADOPASS_RENDER_PREVIEW_DIR") {
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        let pixels: Vec<u8> = buffer.into_iter().flat_map(|p| [p.r, p.g, p.b]).collect();
        image::save_buffer(
            dir.join(format!("{name}.png")),
            &pixels,
            width,
            height,
            image::ColorType::Rgb8,
        )
        .unwrap();
    }
}

#[test]
fn renders_native_screens() {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(PreviewPlatform(window.clone()))).unwrap();
    let ui = AppWindow::new().unwrap();
    ui.set_es(true);
    ui.set_dark(false);
    ui.set_exists(true);
    ui.set_version(env!("CARGO_PKG_VERSION").into());
    ui.set_profiles(ModelRc::new(VecModel::from(vec![SharedString::from(
        "Principal",
    )])));
    ui.set_auth_password("fictional-preview".into());
    ui.show().unwrap();
    render(&window, "01-locked-light", 1180, 760);
    ui.set_dark(true);
    render(&window, "02-locked-dark", 1180, 760);

    ui.set_auth_password("".into());
    ui.set_unlocked(true);
    ui.set_folders(ModelRc::new(VecModel::from(vec![
        SharedString::from("Personal"),
        SharedString::from("Trabajo"),
        SharedString::from("Desarrollo"),
    ])));
    ui.set_folder_counts(ModelRc::new(VecModel::from(vec![
        SharedString::from("12"),
        SharedString::from("4"),
        SharedString::from("8"),
    ])));
    ui.set_rows(ModelRc::new(VecModel::from(vec![
        VaultRow {
            id: "1".into(),
            title: "Correo personal".into(),
            subtitle: "demo@example.invalid".into(),
            kind: "login".into(),
            favorite: true,
            marked: false,
        },
        VaultRow {
            id: "2".into(),
            title: "Acceso al servidor".into(),
            subtitle: "VPS de pruebas".into(),
            kind: "ssh".into(),
            favorite: false,
            marked: false,
        },
        VaultRow {
            id: "3".into(),
            title: "Tarjeta de prueba".into(),
            subtitle: "Tarjeta".into(),
            kind: "card".into(),
            favorite: false,
            marked: false,
        },
        VaultRow {
            id: "4".into(),
            title: "Notas privadas".into(),
            subtitle: "Nota segura".into(),
            kind: "note".into(),
            favorite: false,
            marked: false,
        },
        VaultRow {
            id: "5".into(),
            title: "Base de datos local".into(),
            subtitle: "Desarrollo".into(),
            kind: "database".into(),
            favorite: false,
            marked: false,
        },
    ])));
    ui.set_tag_options(ModelRc::new(VecModel::from(vec![SharedString::from("correo"),SharedString::from("personal")])));
    ui.set_page_text("1–5 / 5".into());
    render(&window, "03-vault-empty-dark", 1180, 760);
    // The global-in-window shortcut must focus the search field, not just toggle state.
    {
        use slint::platform::{Key, WindowEvent};
        ui.window().dispatch_event(WindowEvent::KeyPressed {
            text: Key::Control.into(),
        });
        ui.window()
            .dispatch_event(WindowEvent::KeyPressed { text: "f".into() });
        ui.window()
            .dispatch_event(WindowEvent::KeyReleased { text: "f".into() });
        ui.window().dispatch_event(WindowEvent::KeyReleased {
            text: Key::Control.into(),
        });
        ui.window()
            .dispatch_event(WindowEvent::KeyPressed { text: "z".into() });
        assert_eq!(
            ui.get_query().as_str(),
            "z",
            "search shortcut did not focus the field"
        );
        ui.set_query("".into());
    }

    ui.set_selected_id("1".into());
    ui.set_item_kind("login".into());
    ui.set_item_title("Correo personal".into());
    ui.set_item_user("demo@example.invalid".into());
    ui.set_item_url("https://example.invalid".into());
    ui.set_item_notes("Cuenta de prueba. No contiene credenciales reales.".into());
    ui.set_item_folder("Personal".into());
    ui.set_item_tags("correo".into());
    ui.set_selected_favorite(true);
    render(&window, "04-vault-selected-dark", 1180, 760);
    ui.set_dark(false);
    render(&window, "05-vault-selected-light", 1180, 760);
    render(&window, "06-vault-compact-light", 880, 580);
    ui.set_editing(true);
    render(&window, "07-edit-light", 1180, 760);
    ui.set_editing(false);
    ui.set_panel("settings".into());
    render(&window, "08-settings-light", 1180, 760);
    ui.set_panel("browser".into());
    render(&window, "browser-setup", 880, 580);
    ui.set_browser_active(true);
    render(&window, "browser-ready", 1180, 760);
    ui.set_panel("vault".into());
    ui.set_suite_open(true);
    render(&window, "09-about-light", 1180, 760);
    ui.set_suite_open(false);
    ui.set_panel("feedback".into());
    render(&window, "10-feedback-light", 1180, 760);
    ui.set_suite_welcome(true);
    ui.set_suite_update("No hay paquetes nativos compatibles en el catálogo.".into());
    render(&window, "11-welcome", 1180, 760);
    ui.hide().unwrap();
}
