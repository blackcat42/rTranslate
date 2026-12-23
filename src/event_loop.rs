use crate::{GLOBAL_SETTINGS, app_state::AppState, app_view::AppView, settings, types::{AppEvent, TrayEvent}, utils::screen_ocr::ScreenOCR};
use debug_print::{debug_println as dprintln};
use fltk::{
    app,
    prelude::*,
};
use single_instance::SingleInstance;
use crate::utils::helpers::{
    app_message, 
};
use std::env;
use std::fs::File; 
use std::io::BufReader;

use get_selected_text::get_selected_text; //todo: high ram usage

use global_hotkey::{
    GlobalHotKeyManager, 
    GlobalHotKeyEvent, 
    HotKeyState, 
    hotkey::{HotKey}
    //hotkey::{HotKey, Modifiers, Code}
};

use unicode_segmentation::UnicodeSegmentation;

pub fn run(app: app::App, app_sender: app::Sender<AppEvent>, app_receiver: app::Receiver<AppEvent>, instance: SingleInstance, app_state: &mut AppState, app_view: &mut AppView) {

    let mut screen_ocr = ScreenOCR::new(app_sender);
    
    //HOTKEYS
    //TODO: github.com/iholston/win-hotkeys; github.com/obv-mikhail/InputBot
    let manager = GlobalHotKeyManager::new().unwrap_or_else(|e| {
        app_message("GlobalHotKeyManager");
        panic!("Error: {}", e);
    });
    let translate_hotkey = &GLOBAL_SETTINGS.translate_hotkey;
    let tr_hotkey_id: Option<u32> = if !translate_hotkey.is_empty() {
        if let Ok(hotkey) = translate_hotkey.parse::<HotKey>() {
            let _ = manager.register(hotkey);
            Some(hotkey.id())
        } else {
            app_message("Failed to parse translate hotkey");
            None
        }
    } else {
        None
    };
    let dict_hotkey = &GLOBAL_SETTINGS.dict_hotkey;
    let dict_hotkey_id: Option<u32> = if !dict_hotkey.is_empty() {
        if let Ok(hotkey) = dict_hotkey.parse::<HotKey>() {
            let _ = manager.register(hotkey);
            Some(hotkey.id())
        } else {
            app_message("Failed to parse dict hotkey");
            None
        }
    } else {
        None
    };
    let ocr_hotkey = &GLOBAL_SETTINGS.ocr_hotkey;
    let ocr_hotkey_id: Option<u32> = if !ocr_hotkey.is_empty() {
        if let Ok(hotkey) = ocr_hotkey.parse::<HotKey>() {
            let _ = manager.register(hotkey);
            Some(hotkey.id())
        } else {
            app_message("Failed to parse ocr hotkey");
            None
        }
    } else {
        None
    };
    let tts_hotkey = &GLOBAL_SETTINGS.tts_hotkey;
    let tts_hotkey_id: Option<u32> = if !tts_hotkey.is_empty() {
        if let Ok(hotkey) = tts_hotkey.parse::<HotKey>() {
            let _ = manager.register(hotkey);
            Some(hotkey.id())
        } else {
            app_message("Failed to parse tts hotkey");
            None
        }
    } else {
        None
    };

    std::thread::spawn(move || loop {
        //dprintln!("hotkeys event loop");
        if let Ok(event) = GlobalHotKeyEvent::receiver().recv() { 
            app_sender.send(AppEvent::HotKey(event));
        }
    });
    /*
    while app.wait() {
        if app::event() == fltk::enums::Event::KeyUp {
            let key = app::event_key();
            match key {
                fltk::enums::Key::Left => dprintln!("ArrowLeft"),
                _ => ()
            };
            //handle_key(key);
        }
    }*/

    /*let watchdog_counter = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
    std::thread::spawn({
        let watchdog_counter = watchdog_counter.clone();
        move || {
            loop {
                std::thread::sleep(std::time::Duration::from_secs(10));
                let iterations = watchdog_counter.swap(0, std::sync::atomic::Ordering::Relaxed);
                dprintln!("{}", iterations);
                if iterations > 500 {
                    app_sender.send(AppEvent::Message("The application detected an internal event loop error that was causing high CPU usage. Please restart rTranslate.".into()));
                    //break;
                }
                break;
            }
        }
    });*/

    while app.wait() {
        //let ev = fltk::app::event(); 
        //dprintln!("Main loop awoken by event: {:?}", &ev);
        #[allow(clippy::while_let_loop)]
        loop {
            if let Some(msg) = app_receiver.recv() {
                dprintln!("app main loop - recv");
                //dbg!(&msg);
                match msg {
                    //TODO: get ui_state from database by given src- and translation id's (single source of truth)
                    //or use global object (?) if db is not supported
                    AppEvent::UpdateUi(state, is_new_source) => {
                        app_view.update_ui(state, is_new_source);
                        if !app_state.is_processing() {
                            app_view.transl_popup.stop_button.hide();
                        }
                    }
                    AppEvent::UpdateUiDict(state, is_new_source) => {
                        app_view.update_ui_dict(state, is_new_source);
                    }
                    AppEvent::ClearUi(is_dict) => {
                        app_view.clear_ui(is_dict);
                    }

                    AppEvent::SetWaiting(text, is_dict, show_stop_btn) => {
                        app_view.set_waiting(text, is_dict, show_stop_btn);
                    }
                    AppEvent::SetWaitingWithStream(is_dict) => {
                        app_view.set_waiting_with_stream(is_dict);
                    }
                    AppEvent::ClearHighlights => {
                        app_view.clear_highlights();
                    }
                    AppEvent::SetReady(error, is_dict) => {
                        app_view.set_ready(error, is_dict);
                        if !app_state.is_processing() {
                            app_view.transl_popup.stop_button.hide();
                        }
                    }
                    AppEvent::TerminateAll => {
                        //TODO: dictionaries, tts, etc.
                        for t in app_state.translators.iter_mut() {
                            t.1.terminate();
                        }
                        for t in app_state.tts_services.iter_mut() {
                            t.1.terminate();
                        }
                        app_view.transl_popup.stop_button.hide();
                    }

                    AppEvent::UpdateTTState(id) => {
                        match app_state.get_tts_entries(id) {
                            Ok((src_text, tts_arr, prnn_arr)) => {
                                let _ = app_state.set_src_text(&src_text, false, false);
                                let _ = app_state.set_src_text(&src_text, true, false);
                                let _ = app_state.translate(true, false);
                                let _ = app_state.request_dict_entry(true, false);
                                app_view.set_tts_browser_data(tts_arr);
                                app_view.set_dict_assets_browser_data(prnn_arr);
                            }
                            Err(e) => {
                                app_view.set_status(e.to_string().as_str(), true, false);
                            }
                        }
                    }
                    AppEvent::SetSrcLang(lng) => {
                        app_state.selected_src = lng.clone();
                        //TODO: update views
                        app_view.set_src_lang(lng);
                    }
                    AppEvent::SetTargetLang(lng) => {
                        app_state.selected_target = lng.clone();
                        //TODO: update views
                        app_view.set_target_lang(lng);
                    }
                    AppEvent::ToggleSplitView(force) => {
                        if !force {
                            if app_view.split_view < 2 {
                                app_view.split_view += 1;
                                app_view.split_view_global = app_view.split_view;
                            } else {
                                app_view.split_view = 0;
                                app_view.split_view_global = 0;
                            }
                        } else {
                            app_view.split_view = if (1..=2).contains(&app_view.split_view_global) { 
                                app_view.split_view_global 
                            } else { 1 };
                        }
                        app_view.update_split_view(false);
                    }
                    AppEvent::SetTranslator(translator) => {
                        app_state.selected_translator = translator.clone();
                        if let Some(tr_struct) = app_state.translators.get(translator.as_str()) {
                            let tr_name = tr_struct.get_name();
                            let force_split_view = tr_struct.get_opts().force_split_view;
                            if force_split_view {
                                app_view.split_view = if (1..=2).contains(&app_view.split_view_global) { 
                                    app_view.split_view_global 
                                } else { 1 };
                                app_view.update_split_view(false);
                            } else {
                                app_view.split_view = app_view.split_view_global;
                                app_view.update_split_view(true);
                            }
                            app_view.set_translator(tr_name, translator.as_str());
                        }
                    }
                    AppEvent::SetDict(dict) => {
                        app_state.selected_dict = dict.clone();
                        if let Some(dict_struct) = app_state.dictionaries.get(dict.as_str()) {
                            let dict_name = dict_struct.get_name();
                            app_view.set_dict(dict_name, dict.as_str());
                        }
                    }
                    AppEvent::SetTTSEngine(tts, voice) => {
                        app_state.selected_tts_service = tts.clone();
                        app_state.selected_tts_voice = voice.clone();

                        if let Some(tts_struct) = app_state.tts_services.get(tts.as_str()) {
                            let tts_name = tts_struct.get_name();
                            app_view.set_tts_engine(tts_name, &voice);
                        }
                        
                    }
                    AppEvent::SetPRNNEngine(prnn) => {
                        app_state.selected_prnn_source = prnn.clone();

                        if let Some(prnn_struct) = app_state.prnn_services.get(prnn.as_str()) {
                            let prnn_name = prnn_struct.get_name();
                            app_view.set_prnn_service(prnn_name);
                        }
                        
                    }

                    AppEvent::ToggleFav(is_dict) => {
                        if is_dict {
                            let _ = app_state.toggle_fav(&app_view.dict_popup.src_dict, is_dict);
                        } else {
                            let _ = app_state.toggle_fav(&app_view.transl_popup.src, is_dict);
                        }
                        if let Ok(favs) = app_state.get_fav_entries() {
                            app_view.update_fav_browser(favs);
                        }
                    }

                    AppEvent::SaveTranslation(tr_result) => {
                        let _ = app_state.insert_transl(tr_result);
                        if let Ok(h) = app_state.get_history_entries() {
                            app_view.update_history_browser(h);
                        }
                        
                    }
                    AppEvent::SaveDictEntry(dict_result) => {
                        let _ = app_state.insert_dict_entry(dict_result);
                        if let Ok(h) = app_state.get_history_entries() {
                            app_view.update_history_browser(h);
                        }
                    }

                    AppEvent::SetStatus(text, is_error, is_dict) => {
                        app_view.set_status(&text, is_error, is_dict);
                    }
                    AppEvent::Message(text) => {
                        app_message(&text);
                        //TODO: use winapi and raw window handle? native dialog?
                        // if !app_view.main_win.window.shown() {
                        //     app_view.main_win.window.show();
                        //     app_message(&text);
                        //     app_view.main_win.window.hide();
                        // } else {
                        //     app_message(&text);
                        // }                             
                    }
                    AppEvent::CloseSettings => {
                        if let Some(ref mut s) = app_view.settings_win {
                            s.window.hide();
                            app::delete_widget(s.window.clone());
                        }
                        app_view.settings_win = None;
                    }
                    AppEvent::BackupSettings => {
                        match settings::app_settings::make_backup() {
                            Ok(_) => {
                                app_message("backup file created");
                            }
                            Err(e) => {
                                app_message(&e.to_string());
                            }
                        }
                    }
                    AppEvent::TrayMenuEvent(tray_event) => {
                        dprintln!("{:?}", tray_event);
                        match tray_event {
                            TrayEvent::ShowMainWin => {
                                app_view.main_win.window.show();
                                let _ = app_view.main_win.window.take_focus();
                            }
                            TrayEvent::ShowPopupWin => {
                                app_view.show_popup(false, false);
                            }
                            TrayEvent::ShowPopupDictWin => {
                                app_view.show_popup(true, false);
                            }
                            TrayEvent::Settings => {
                                app_view.main_win.window.hide();
                                app_view.transl_popup.window.hide();
                                app_view.dict_popup.window.hide();
                                if let Some(ref mut s) = app_view.settings_win {
                                    crate::utils::widgets::TaskbarExt::show_with_taskbar(&mut s.window);
                                } else {
                                    let settings_win = crate::app_view::settings_win::SettingsWinView::new(app_sender);
                                    app_view.settings_win = Some(settings_win);
                                }
                            }
                            TrayEvent::Exit => {
                                app::quit();
                            }
                            //_ =>  {}
                        }
                    }
                    AppEvent::HotKey(e) => 'hotkey_arm: {
                        dbg!(e);
                        if e.state == HotKeyState::Released {
                            #[allow(clippy::needless_late_init)]
                            let is_dict: bool;
                            if Some(e.id) == tr_hotkey_id {
                                is_dict = false;
                            } else if Some(e.id) == dict_hotkey_id {
                                is_dict = true;
                            } else if Some(e.id) == ocr_hotkey_id {
                                app_sender.send(AppEvent::OCRInit);
                                break 'hotkey_arm;
                            } else if Some(e.id) == tts_hotkey_id {
                                if GLOBAL_SETTINGS.tts_dropdown  {
                                    app_view.show_tts_menu();
                                } else {
                                    app_sender.send(AppEvent::TTSelectedText(None, None));
                                }
                                break 'hotkey_arm;
                            } else {
                                break 'hotkey_arm;
                            }
                            if let Some(w) = app::focus() {
                                if let Some(display) = fltk::text::TextDisplay::from_dyn_widget(&w)
                                && let Some(buffer) = display.buffer() {
                                    let selected = buffer.selection_text();
                                    if !selected.is_empty() {
                                        app_sender.send(AppEvent::TranslateText(selected, is_dict, false));
                                    }
                                }
                            } else {
                                match get_selected_text() {
                                    Ok(selected_text) => {
                                        app_sender.send(AppEvent::TranslateText(selected_text, is_dict, true));
                                    },
                                    Err(_) => {
                                        app_view.set_status("An error occurred while getting the selected text", true, false);
                                        dprintln!("An error occurred while getting the selected text");
                                        app_view.show_popup(false, true);
                                    }
                                }
                            }
                        }
                    }
                    AppEvent::TranslateText(text, mut is_dict, hotspot) => 'translate_text_arm: {
                        if GLOBAL_SETTINGS.single_word_to_dict 
                           && !is_dict 
                           && text.trim().unicode_words().count() == 1 {
                            is_dict = true;
                        }
                        if let Err(set_src_error) = app_state.set_src_text(&text, is_dict, true) {
                            app_view.set_status(set_src_error.to_string().as_str(), true, is_dict);
                            app_view.show_popup(is_dict, hotspot);
                        } else {
                            if let Ok(h) = app_state.get_history_entries() {
                                app_view.update_history_browser(h);
                            }
                            
                            app_view.show_popup(is_dict, hotspot);
                            //app_view.clear_ui(is_dict); //clear status, title and translation buffer
                            if app_view.split_view > 0 && !is_dict {
                                break 'translate_text_arm;
                            }
                            if !is_dict {
                                if let Err(tr_error) = app_state.translate(false, false) {
                                    app_sender.send(AppEvent::SetReady(Some(tr_error.to_string()), false));
                                    //app_view.set_status(tr_error.to_string().as_str(), true, false);
                                }
                            } else if let Err(dict_error) = app_state.request_dict_entry(false, false) {
                                app_sender.send(AppEvent::SetReady(Some(dict_error.to_string()), true));
                                //app_view.set_status(dict_error.to_string().as_str(), true, true);
                            }
                        }
                    }
                    AppEvent::TranslateExistingText(mut fail_if_not_exist, force, check_buf) => 'translate_arm: {
                        //if triggered by translatebutton near to TextEditor: check_buf == true
                        //app_view.clear_ui(false);
                        //dbg!(app_state.split_view);
                        //dbg!(check_buf);
                        if app_view.split_view > 0 && !check_buf && !force {
                            fail_if_not_exist = true;
                        }
                        let should_update = !fail_if_not_exist;
                        if check_buf && (app_view.src_buf.text() != app_view.transl_popup.src)
                            && let Err(set_src_error) = app_state.set_src_text(&app_view.src_buf.text(), false, should_update) {
                                app_view.set_status(set_src_error.to_string().as_str(), true, false);
                                break 'translate_arm;
                        }
                        if should_update {
                            if let Ok(h) = app_state.get_history_entries() {
                                app_view.update_history_browser(h);
                            }
                        }
                        if let Err(error) = app_state.translate(fail_if_not_exist, force) {
                            app_sender.send(AppEvent::SetReady(Some(error.to_string()), false));
                            //app_sender.send(AppEvent::SetStatus(error.to_string().as_str().into(), true, false));
                            //app_view.set_status(error.to_string().as_str(), true, false);
                        }
                    }
                    AppEvent::RequestDictEntry(text, fail_if_not_exist, force, check_buf) => 'request_dict_arm: {
                        //app_view.clear_ui(true);
                        let should_update = !fail_if_not_exist;
                        if let Some(t) = text {
                           if let Err(set_src_error) = app_state.set_src_text(&t, true, should_update) {
                                app_view.set_status(set_src_error.to_string().as_str(), true, true);
                                break 'request_dict_arm;
                            } 
                        } else if check_buf && (app_view.src_buf.text() != app_view.dict_popup.src_dict) { //only src_buf in main_window is editable
                            if let Err(set_src_error) = app_state.set_src_text(&app_view.src_buf.text(), true, should_update) {
                                app_view.set_status(set_src_error.to_string().as_str(), true, true);
                                break 'request_dict_arm;
                            }
                        }
                        if should_update {
                            if let Ok(h) = app_state.get_history_entries() {
                                app_view.update_history_browser(h);
                            }
                        }
                        if let Err(error) = app_state.request_dict_entry(fail_if_not_exist, force) {
                            app_sender.send(AppEvent::SetReady(Some(error.to_string()), true));
                            //app_sender.send(AppEvent::SetStatus(error.to_string().as_str().into(), true, true));
                            //app_view.set_status(error.to_string().as_str(), true, true);
                        }
                    }
                    AppEvent::SendToDict() => {
                        //app_view.clear_ui(true);
                        if let Err(set_src_error) = app_state.set_src_text(&app_view.transl_popup.src, true, true) {
                            app_sender.send(AppEvent::SetReady(Some(set_src_error.to_string()), false));
                            //app_view.set_status(set_src_error.to_string().as_str(), true, true);
                        } else if let Err(dict_error) = app_state.request_dict_entry(false, false) {
                            app_sender.send(AppEvent::SetReady(Some(dict_error.to_string()), true));
                            //app_view.set_status(dict_error.to_string().as_str(), true, true);
                        }
                    }
                    
                    AppEvent::TTSelectedText(s, v) => {
                        if let Some(w) = app::focus() {
                            if let Some(display) = fltk::text::TextDisplay::from_dyn_widget(&w)
                            && let Some(buffer) = display.buffer() {
                                let selected = buffer.selection_text();
                                if !selected.is_empty() 
                                && let Err(e) = app_state.run_tts(Some(selected), s, v) {
                                    app_message(&e.to_string());
                                }
                            }
                        } else {
                            match get_selected_text() {
                                Ok(selected_text) => {
                                    if let Err(e) = app_state.run_tts(Some(selected_text), s, v) {
                                        app_message(&e.to_string());
                                    }
                                    //app_sender.send(AppEvent::TTString(Some(selected_text), s, v));
                                },
                                Err(_) => {
                                    app_view.set_status("An error occurred while getting the selected text", true, false);
                                    dprintln!("An error occurred while getting the selected text");
                                    app_view.show_popup(false, true);
                                }
                            }
                        }
                        
                    }
                    AppEvent::TTSRun(t, s, v) => {
                        if let Err(e) = app_state.run_tts(t, s, v) {
                            app_message(&e.to_string());
                        }
                    }

                    AppEvent::OCRInit => {
                        if let Err(e) = screen_ocr.process_image() {
                            app_message(&e.to_string());
                        }
                    }
                    AppEvent::OCRDrop => {
                        screen_ocr.clear();
                    }
                    AppEvent::OCRCropUpdate(crop) => {
                        screen_ocr.update_crop(crop);
                    }
                    AppEvent::OCRun => {
                        if let Err(e) = screen_ocr.run_ocr() {
                            app_message(&e.to_string());
                        }
                    }
                    AppEvent::OCRSuccess(s) => {
                        screen_ocr.set_ocr_results(s);
                    }

                    AppEvent::PRNNString(force, source) => {
                        app_view.dict_popup.prnn_index += 1;
                        if let Err(error) = app_state.run_prnn(app_view.dict_popup.prnn_index, force, source) {
                            app_sender.send(AppEvent::SetReady(Some(error.to_string()), true));
                        }
                    }
                    AppEvent::SavePRNN((src_id, prnn_service_uid, filename)) => {
                        let _file = app_state.insert_prnn(src_id, &prnn_service_uid, &filename);
                        //if let Ok(file) = file {
                            //let filename = format!("{}.ogg", file);
                            //app_sender.send(AppEvent::TTSPlay(file));
                        //}
                        //let _ = app_state.update_browser(); 
                    }
                    AppEvent::TTSave(src_id, tts_engine, tts_voice, filename) => {
                        let file = app_state.insert_tts(
                            src_id, 
                            &tts_engine, 
                            &tts_voice,
                            &filename
                        );
                        if let Ok(file) = file {
                            app_sender.send(AppEvent::PlayAudio(file, false));
                        }
                    }
                    AppEvent::PlayAudio(filename, is_prnn) => {
                        app_sender.send(AppEvent::SetReady(None, false));
                        if !is_prnn {
                            app_view.transl_popup.set_last_tts_path(Some(filename.clone())); //TODO src_id check
                        } else {
                            app_view.dict_popup.set_last_prnn_path(Some(filename.clone())); //TODO src_id check
                        }
                        
                        let audio_path = format!(r"tts_cache\{filename}");

                        std::thread::spawn({
                            let working_dir = env::current_dir().expect("current_dir");
                            let audio_path = working_dir.join(audio_path);

                            move || {
                                let stream_handle = rodio::OutputStreamBuilder::open_default_stream()
                                    .expect("open default audio stream");
                                let file = BufReader::new(File::open(audio_path)
                                    .expect("BufReader"));
                                // Note that the playback stops when the sink is dropped
                                let sink = rodio::play(stream_handle.mixer(), file)
                                    .expect("rodio::play");
                                sink.sleep_until_end();
                                //TODO: statusbar
                            }
                        });
                        app::awake();
                    }
                    AppEvent::AppendToStreamBuf(chunk) => {
                        dprintln!("{:?}", chunk);
                        app_view.append_to_stream_buf(&chunk);
                    }
                    AppEvent::Copy(is_dict) => {
                        if !is_dict {
                            let transl_text = app_view.translation_buf.text();
                            app::copy(&transl_text);
                        } else {
                            let text = app_view.dict_buf.text();
                            app::copy(&text);
                        }
                        crate::utils::toast::show_toast("Copied");
                    }
                    AppEvent::WriteSettingsAndRestart(s) => {
                        //settings::app_settings::write(s);
                        //restart
                        if settings::app_settings::write(*s).is_ok() {
                            drop(instance); 
                            std::process::Command::new(env::current_exe().unwrap())
                                .args(env::args().skip(1))
                                .spawn()
                                .expect("err");
                            std::process::exit(0);
                        }
                    }
                    AppEvent::SaveSrcText(s) => {
                        let _ = app_state.insert_src(&s, true);
                        if let Ok(h) = app_state.get_history_entries() {
                            app_view.update_history_browser(h);
                        }
                    }

                    AppEvent::Previous(is_dict) => {
                        if let Ok(prev_text) = app_state.find_prev_src(app_state.src_id) {
                            
                            if !is_dict {
                                let _ = app_state.set_src_text(&prev_text, false, false);
                                if let Err(tr_error) = app_state.translate(true, false) {
                                    app_sender.send(AppEvent::SetReady(Some(tr_error.to_string()), false));
                                }
                            } else {
                                let _ = app_state.set_src_text(&prev_text, true, false);
                                if let Err(tr_error) = app_state.request_dict_entry(true, false) {
                                    app_sender.send(AppEvent::SetReady(Some(tr_error.to_string()), true));
                                }
                            }
                            if let Some(ref mut btns) = app_view.transl_popup.history_btns {
                                btns.1.activate();
                            }
                            if let Some(ref mut btns) = app_view.dict_popup.history_btns {
                                btns.1.activate();
                            }
                        }
                    }
                    AppEvent::Next(is_dict) => {
                        if let Ok(prev_text) = app_state.find_next_src(app_state.src_id) {
                            
                            if !is_dict {
                                let _ = app_state.set_src_text(&prev_text, false, false);
                                if let Err(tr_error) = app_state.translate(true, false) {
                                    app_sender.send(AppEvent::SetReady(Some(tr_error.to_string()), false));
                                }
                            } else {
                                let _ = app_state.set_src_text(&prev_text, true, false);
                                if let Err(tr_error) = app_state.request_dict_entry(true, false) {
                                    app_sender.send(AppEvent::SetReady(Some(tr_error.to_string()), true));
                                }
                            }
                            
                        } else {
                            if let Some(ref mut btns) = app_view.transl_popup.history_btns {
                                btns.1.deactivate();
                            }
                            if let Some(ref mut btns) = app_view.dict_popup.history_btns {
                                btns.1.deactivate();
                            }
                        }
                    }
                }
            } else {
                /*if ev != fltk::enums::Event::Move && ev != fltk::enums::Event::Drag {
                    watchdog_counter.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                }*/
                break;
            }
        }
    }

    // #[cfg(not(target_os = "windows"))]
    // app.run().unwrap();
    
}
