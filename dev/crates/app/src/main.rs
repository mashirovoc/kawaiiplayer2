#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod channels;
mod assets;
mod fonts;
mod detail;
mod menu;
mod mini;
mod pages;
mod platform_glue;
mod settings_page;
mod sound;
mod splash;
mod transport;
mod state;
mod theme_bridge;
mod video_panel;
mod video_view;
mod view;
mod widgets;

use gpui_kit::*;

fn init_logging() {
    let dir = kp_core::paths::logs_dir();
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("kawaiiplayer2.log")) {
        let _ = tracing_subscriber::fmt().with_writer(std::sync::Mutex::new(f)).with_ansi(false).with_env_filter("warn,kp_player=info,kp_library=info,kawaiiplayer2=info").try_init();
    }
}

fn main() {
    init_logging();
    // インストーラーから: 「既定のアプリ」の候補に登録/解除して終了する
    if let Some(flag) = std::env::args().nth(1).filter(|a| a == "--register" || a == "--unregister") {
        kp_core::i18n::set_language(kp_core::i18n::resolve(&kp_core::settings::Settings::load().language));
        if flag == "--register" {
            if let Err(e) = platform_glue::register_file_types() {
                tracing::error!("既定のアプリへの登録に失敗: {e}");
            }
        } else {
            platform_glue::unregister_file_types();
        }
        return;
    }
    // 引数の解釈と多重起動の防止 (2 回目の起動は、ファイルを起動中のウィンドウへ渡して終了する)
    let args = platform_glue::parse_args();
    if platform_glue::already_running(&args) {
        return;
    }
    let _ = platform_glue::STARTUP.set(args);
    std::panic::set_hook(Box::new(|info| tracing::error!("panic: {info}")));

    gpui_kit::application().with_assets(assets::AppAssets).run(|cx| {
        gpui_kit::init(cx);
        fonts::ensure(kp_core::i18n::resolve(&kp_core::settings::Settings::load().language), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1280.0), px(800.0)), cx))),
            window_min_size: Some(size(px(800.0), px(560.0))),
            titlebar: Some(TitlebarOptions { title: Some(kp_core::i18n::APP_NAME.into()), ..Default::default() }),
            ..Default::default()
        };
        let (main_handle, _) = gpui_kit::open_window(options, cx, |window, cx| cx.new(|cx| splash::Shell::new(window, cx))).expect("ウィンドウを開けません");
        // 本体ウィンドウが閉じたら終了する (ミニウィンドウだけが残らないように)
        let main_id = main_handle.window_id();
        cx.on_window_closed(move |cx, id| {
            if id == main_id || cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        cx.activate(true);
    });
}
