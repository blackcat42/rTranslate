#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(clippy::get_first)]
#![allow(clippy::collapsible_match)]

use debug_print::{debug_println as dprintln};

use fltk::{
    app,
    prelude::*,
};

use anyhow::{anyhow, Result};
use std::str::FromStr;
use sys_locale::get_locale;
use rusqlite::{params, params_from_iter, Connection};
use tray_item::{IconSource, TrayItem};

mod tr_services;
mod dict_services;
mod prnn_services;
mod tts_services;

mod event_loop;
mod types;
mod app_state;
mod app_view;
mod utils;
use types::{
    AppEvent, 
    TrayEvent
};
use app_state::{AppState};
use app_view::{AppView};
use std::sync::{LazyLock};

use utils::helpers::{
    app_message, 
    //screen_center
};
use crate::utils::helpers::RE_UID;
mod settings;
use settings::{Settings, UIConfig};

static GLOBAL_SETTINGS: LazyLock<Settings> = LazyLock::new(|| {
    if !std::path::Path::new("./settings.json").exists() {
        let locale = get_locale().unwrap_or_else(|| "en-US".to_string());
        let locale: String = locale.chars().take(2).collect();
        dprintln!("{}", locale);
        let default_settings_file ="./settings.default.json5".to_string();
        // if !std::path::Path::new(&default_settings_file).exists() {
        //     default_settings_file = "./i18n/settings.json.en.default".to_string();
        //     //TODO: impl default for struct
        // }

        std::fs::copy(default_settings_file, "./settings.json").unwrap_or_else(|e| {
            app_message("Failed to open settings.json");
            panic!("Error: {}", e);
        });
    }
    settings::app_settings::from_file("./settings.json")
});
static UICONFIG: LazyLock<UIConfig> = LazyLock::new(|| {
    settings::ui_config::from_file("ui_config.json")
});

fn main() {

    if let Ok(mut exe_path) = std::env::current_exe() {
        exe_path.pop();
        dprintln!("{exe_path:?}");
        let _ = std::env::set_current_dir(exe_path);
    }

    //fltk::image::Image::set_scaling_algorithm(fltk::image::RgbScaling::Nearest);
    //app::set_visual(fltk::enums::Mode::Rgb8).unwrap();
    
    LazyLock::force(&GLOBAL_SETTINGS);
    LazyLock::force(&utils::i18n::LOCALIZATION);

    if !GLOBAL_SETTINGS.enable_fltk_dpi_scaling {
        let screens = app::screen_count();
        for i in 0..screens {
            app::set_screen_scale(i, 1.0);
        }
    }
    app::keyboard_screen_scaling(false);

    let app = app::App::default().with_scheme(app::Scheme::Base);
    let (app_sender, app_receiver) = app::channel::<AppEvent>();

    let instance = single_instance::SingleInstance::new("rtranslate").unwrap();
    if !instance.is_single() {
        app_message("rTranslate is already running");
        std::process::exit(1);
    }

    let conn = if GLOBAL_SETTINGS.use_db {
        Connection::open("history.db").ok()
    } else {
        None
    };

    if GLOBAL_SETTINGS.history_max_entries >= 0 && conn.is_some() {
        let _ = clear_history(&conn);
    }
    
    let mut dummy_win = fltk::window::Window::new(0, 0, 0, 0, "");
    dummy_win.set_border(false);
    dummy_win.end();
    dummy_win.show();
    dummy_win.set_pos(-100, -100);

    let mut app_view = AppView::new(app_sender);
    let mut app_state = AppState::new(app_sender, conn);

    let _ = app_state.init_db();

    //PATHS
    let working_dir = std::env::current_dir().unwrap_or_else(|e| {
        app_message("current_dir");
        panic!("Error: {}", e);
    });

    //create directories
    let audio_path = working_dir.join("tts_cache");
    if let Err(err) = std::fs::create_dir_all(audio_path) {
        dprintln!("{err:?}");
    }
    let cookies_path = working_dir.join("cookies");
    if let Err(err) = std::fs::create_dir_all(cookies_path) {
        dprintln!("{err:?}");
    }

    //TRAY
    let mut tray = TrayItem::new(
        "rTranslate",
        IconSource::Resource("tray-default"),
    ).unwrap();
    //tray.add_label("rTranslate").unwrap();
    tray.add_menu_item("rTranslate", {
        move || {
            app_sender.send(AppEvent::TrayMenuEvent(TrayEvent::ShowMainWin));
        }
    }).unwrap();
    tray.add_menu_item(t!(screen_ocr), {
        move || {
            app_sender.send(AppEvent::OCRInit);
        }
    }).unwrap();
    tray.inner_mut().add_separator().unwrap();
    tray.add_menu_item(t!(show_popup), {
        move || {
            app_sender.send(AppEvent::TrayMenuEvent(TrayEvent::ShowPopupWin));
        }
    }).unwrap();
    tray.add_menu_item(t!(show_popup_dict), {
        move || {
            app_sender.send(AppEvent::TrayMenuEvent(TrayEvent::ShowPopupDictWin));
        }
    }).unwrap();
    tray.add_menu_item(t!(settings), {
        move || {
            app_sender.send(AppEvent::TrayMenuEvent(TrayEvent::Settings));
        }
    }).unwrap();
    tray.add_menu_item(t!(exit), {
        move || {
            app_sender.send(AppEvent::TrayMenuEvent(TrayEvent::Exit));
        }
    }).unwrap();

    tray.inner_mut().set_leftclick_callback({
        move || {
            match GLOBAL_SETTINGS.tray_icon_clck {
                1 => app_sender.send(AppEvent::TrayMenuEvent(TrayEvent::ShowMainWin)),
                2 => app_sender.send(AppEvent::TrayMenuEvent(TrayEvent::ShowPopupWin)),
                3 => app_sender.send(AppEvent::TrayMenuEvent(TrayEvent::ShowPopupDictWin)),
                _ => {}
            }
        }
    });
    tray.inner_mut().set_doubleclick_callback({
        move || {
            match GLOBAL_SETTINGS.tray_icon_dblclck {
                1 => app_sender.send(AppEvent::TrayMenuEvent(TrayEvent::ShowMainWin)),
                2 => app_sender.send(AppEvent::TrayMenuEvent(TrayEvent::ShowPopupWin)),
                3 => app_sender.send(AppEvent::TrayMenuEvent(TrayEvent::ShowPopupDictWin)),
                _ => {}
            }
        }
    });
    tray.inner_mut().set_middleclick_callback({
        move || {
            match GLOBAL_SETTINGS.tray_icon_mddlclck {
                1 => app_sender.send(AppEvent::TrayMenuEvent(TrayEvent::ShowMainWin)),
                2 => app_sender.send(AppEvent::TrayMenuEvent(TrayEvent::ShowPopupWin)),
                3 => app_sender.send(AppEvent::TrayMenuEvent(TrayEvent::ShowPopupDictWin)),
                _ => {}
            }
        }
    });

    //APP STATE
    
    app_state.init_services();

    if let Ok(h) = app_state.get_history_entries() {
        app_view.update_history_browser(h);
    }
    if let Ok(favs) = app_state.get_fav_entries() {
        app_view.update_fav_browser(favs);
    }

    if (0..=2).contains(&UICONFIG.split_view_global) {
        app_view.split_view_global = UICONFIG.split_view_global;
    }
    if (0..=2).contains(&UICONFIG.split_view) {
        app_view.split_view = UICONFIG.split_view;
        app_view.update_split_view(false);
    }

    if RE_UID.is_match(&UICONFIG.selected_src) {
        app_view.set_src_lang( types::Lang::from_str(&UICONFIG.selected_src).unwrap_or(types::Lang::En) );
    } else {
        app_view.set_src_lang( app_state.selected_src.clone() );
    }
    if RE_UID.is_match(&UICONFIG.selected_target) {
        app_view.set_target_lang( types::Lang::from_str(&UICONFIG.selected_target).unwrap_or(types::Lang::Ru) );
    } else {
        app_view.set_target_lang( app_state.selected_target.clone() );
    }

    if RE_UID.is_match(&UICONFIG.selected_translator) {
        app_sender.send(AppEvent::SetTranslator(UICONFIG.selected_translator.clone()));
    } else {
        app_sender.send(AppEvent::SetTranslator(
            GLOBAL_SETTINGS.translators.get(0).unwrap_or_else(|| {
                app_message("Failed to parse settings.json (translators)");
                panic!("Error");
            }).uid.clone()
        ));
    }
    
    if RE_UID.is_match(&UICONFIG.selected_dict) {
        app_sender.send(AppEvent::SetDict(UICONFIG.selected_dict.clone()));
    } else {
        app_sender.send(AppEvent::SetDict(
            GLOBAL_SETTINGS.dictionaries.get(0).unwrap_or_else(|| {
                app_message("Failed to parse settings.json (dictionaries)");
                panic!("Error");
            }).uid.clone()
        ));
    }

    if RE_UID.is_match(&UICONFIG.selected_tts_service) && RE_UID.is_match(&UICONFIG.selected_tts_voice) {
        app_sender.send(AppEvent::SetTTSEngine(
            UICONFIG.selected_tts_service.clone(),
            UICONFIG.selected_tts_voice.clone()
        ));
    } else {
        app_sender.send(AppEvent::SetTTSEngine(
            GLOBAL_SETTINGS.tts_services.get(0).unwrap_or_else(|| {
                    app_message("Failed to parse settings.json tts_engine");
                    panic!("Error");
                }).uid.clone(),
            GLOBAL_SETTINGS.tts_services.get(0).unwrap_or_else(|| {
                app_message("Failed to parse settings.json tts_voice");
                panic!("Error");
            }).voices.get(0).unwrap_or_else(|| {
                app_message("Failed to parse settings.json tts_voice");
                panic!("Error");
            }).clone()
        ));
    }
    if RE_UID.is_match(&UICONFIG.selected_prnn_service) {
        app_sender.send(AppEvent::SetPRNNEngine(UICONFIG.selected_prnn_service.clone()));
    } else {
        app_sender.send(AppEvent::SetPRNNEngine(
            GLOBAL_SETTINGS.prnn_services.get(0).unwrap_or_else(|| {
                app_message("Failed to parse settings.json prnn_source");
                panic!("Error");
            }).uid.clone()
        ));
    }

    

    event_loop::run(app, app_sender, app_receiver, instance, &mut app_state, &mut app_view);

    //write config before exit    
    let mut config = UICONFIG.clone();
    config.selected_translator = app_state.selected_translator.clone();
    config.selected_dict = app_state.selected_dict.clone();
    config.selected_tts_service = app_state.selected_tts_service.clone();
    config.selected_tts_voice = app_state.selected_tts_voice.clone();
    config.selected_prnn_service = app_state.selected_prnn_source.clone();

    config.selected_src = app_state.selected_src.as_ref().to_string();
    config.selected_target = app_state.selected_target.as_ref().to_string();

    config.split_view = app_view.split_view;
    config.split_view_global = app_view.split_view_global;

    config.main_window_w = app_view.main_win.window.width();
    config.main_window_h = app_view.main_win.window.height();
    //TODO?: app_view.main_win.maximize_active();

    config.popup_w = app_view.transl_popup.window.width();
    config.popup_h = app_view.transl_popup.window.height();
    config.popup_dict_w = app_view.dict_popup.window.width();
    config.popup_dict_h = app_view.dict_popup.window.height();

    settings::ui_config::write(config);

    dprintln!("exit");
}



// fn open_settings() {
//     let path = std::path::Path::new("settings.json");
//     if !path.exists() {
//         return
//     }

//     #[cfg(target_os = "windows")]
//     std::process::Command::new("cmd").args([OsString::from("/C"), OsString::from("start"), path.to_path_buf().into_os_string()]).spawn().ok();

//     #[cfg(target_os = "macos")]
//     std::process::Command::new("open").arg(path.to_path_buf().into_os_string()).spawn().ok();

//     #[cfg(target_os = "linux")]
//     std::process::Command::new("xdg-open").arg(path.to_path_buf().into_os_string()).spawn().ok();
// }


fn clear_history(conn: &Option<Connection>) -> Result<()> {
    
    let history_max_entries = GLOBAL_SETTINGS.history_max_entries;
    if let Some(db) = conn {
        //dprintln!("clear_history");

        let count: i32 = db.query_row(
            "SELECT COUNT(*) FROM src WHERE src.fav = FALSE",
            params![],
            |row| row.get(0),
        )?;
        if history_max_entries >= count || history_max_entries < 0 {
            return Ok(());
        }

        let limit_del = count - history_max_entries;
        //dprintln!("limit_del {}", limit_del);

        let mut data_pr = db.prepare(
            "SELECT id FROM src 
             WHERE src.fav = FALSE ORDER BY updated_at ASC LIMIT :limit"
        )?;

        let mut ids: Vec<u32> = vec![];
        let mut data = data_pr.query(&[(":limit", &limit_del)])?;
        while let Some(row) = data.next()? {
            let id: u32 = row.get(0)?;
            ids.push(id);
        }

        let _ = delete_audio_files_by_ids(conn, ids.clone());

        let placeholders: String = std::iter::repeat_n("?", ids.len()).collect::<Vec<_>>().join(",");
        let query = format!("DELETE FROM src WHERE id IN ({})", placeholders);
        let rows = db.execute(
            &query,
            params_from_iter(ids.iter()),
        )?;
        dprintln!("clear_history; rows deleted {}", rows);
        if GLOBAL_SETTINGS.sqlite_vacuum {
            db.execute("VACUUM", ())?;
        }

        Ok(())

        /*let rows = db.execute(
            "DELETE FROM src 
             WHERE id IN (
               SELECT id 
               FROM src 
               WHERE src.fav = FALSE 
               ORDER BY id ASC 
               LIMIT ?1
             )
            ",
            params![limit_del],
        )?;*/           
    } else {
        Err(anyhow!("db"))
    }
}


fn delete_audio_files_by_ids(conn: &Option<Connection>, ids: Vec<u32>) -> Result<()> {
    let placeholders: String = std::iter::repeat_n("?", ids.len()).collect::<Vec<_>>().join(",");
    if let Some(db) = conn {
        let paths: Vec<Option<String>> = db
            .prepare(&format!("SELECT path FROM tts WHERE src_id IN ({})", placeholders))?
            .query_map(params_from_iter(ids.iter()), |row| row.get(0))?
            .map(|path| path.ok())
            .collect();
        let paths_prnn: Vec<Option<String>> = db
            .prepare(&format!("SELECT path FROM prnn WHERE src_id IN ({})", placeholders))?
            .query_map(params_from_iter(ids.iter()), |row| row.get(0))?
            .map(|path| path.ok())
            .collect();

        let mut is_error = false;

        for path in paths.into_iter().flatten() {
            let audio_path = format!(r"tts_cache\{path}.ogg");
            let working_dir = std::env::current_dir()?;
            let file = working_dir.join(&audio_path);
            if safe_delete(file).is_err() {
                is_error = true;
            }
        }
        for path in paths_prnn.into_iter().flatten() {
            let audio_path = format!(r"tts_cache\{path}");
            let working_dir = std::env::current_dir()?;
            let file = working_dir.join(&audio_path);
            if safe_delete(file).is_err() {
                is_error = true;
            }
        }
        if is_error {
            app_message("Error while clearing audio cache");
        }
        //dprintln!("IDs: {:?}", ids);
        //dprintln!("paths: {:?}", paths);
        
        Ok(())
    } else {
        Err(anyhow!("db"))
    }
}

fn safe_delete(file: std::path::PathBuf) -> Result<()> {
    let working_dir = std::env::current_dir()?;
    let cache_dir = working_dir.join("tts_cache");
    let canonical_path = std::fs::canonicalize(file)?;
    let canonical_base = std::fs::canonicalize(cache_dir)?;
    
    if canonical_path.starts_with(&canonical_base) {
        if let Ok(exist) = canonical_path.try_exists() && exist {
            //dprintln!("File to delete: {}", &canonical_path.display());
            //Ok(())
            match std::fs::remove_file(&canonical_path) {
                Ok(_) => {
                    dprintln!("File deleted: {}", &canonical_path.display());
                    Ok(())
                },
                Err(e) => {
                    eprintln!("Error deleting file: {} ({})", canonical_path.display(), e);
                    Err(e.into())
                }
            }
        } else {
            Err(anyhow!("Error deleting file (not exist)"))
        }
    } else {
        Err(anyhow!("Error deleting file (not in working directory)"))
    }
}