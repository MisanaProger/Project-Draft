//! Визуализатор начертательной геометрии.
//! Сборка под веб: `trunk build --release` (см. README).

mod app;
mod common;
mod constraints;
mod dxf;
mod expr;
mod geom;
mod gost;
mod gostfont;
mod export;
mod history;
mod i18n;
mod homework;
mod icons;
mod measure;
mod mediators;
mod scene;
mod sections;
mod unfold;
mod surfaces;
mod tasks;
mod view2d;
mod view3d;
mod visibility;

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    env_logger::init();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1400.0, 850.0])
            .with_title("Project Draft — начертательная геометрия")
            .with_icon(egui::IconData {
                rgba: app::LOGO_RGBA.to_vec(),
                width: app::LOGO_SIZE,
                height: app::LOGO_SIZE,
            }),
        ..Default::default()
    };
    eframe::run_native(
        "dg_visualizer",
        options,
        Box::new(|cc| Ok(Box::new(app::DgApp::new(cc)))),
    )
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use eframe::wasm_bindgen::JsCast as _;

    eframe::WebLogger::init(log::LevelFilter::Warn).ok();
    let web_options = eframe::WebOptions::default();

    wasm_bindgen_futures::spawn_local(async {
        let document = web_sys::window()
            .expect("no window")
            .document()
            .expect("no document");
        let canvas = document
            .get_element_by_id("the_canvas_id")
            .expect("canvas not found")
            .dyn_into::<web_sys::HtmlCanvasElement>()
            .expect("the_canvas_id is not a canvas");

        let result = eframe::WebRunner::new()
            .start(
                canvas,
                web_options,
                Box::new(|cc| Ok(Box::new(app::DgApp::new(cc)))),
            )
            .await;

        if let Some(loading) = document.get_element_by_id("loading_text") {
            match result {
                Ok(_) => loading.remove(),
                Err(e) => {
                    loading.set_inner_html("<p>Не удалось запустить приложение. Подробности — в консоли браузера.</p>");
                    panic!("failed to start eframe: {e:?}");
                }
            }
        }
    });
}
