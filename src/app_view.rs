use debug_print::{debug_println as dprintln};
use fltk::{
    app,
    prelude::*,
    //window,
    //window::DoubleWindow,
    text,
    enums,
    //browser,
    //button,
    group,
    image::PngImage,
    //image::IcoImage,
    //frame::Frame,
};

//use std::rc::Rc;
//use std::cell::RefCell;
use std::time::Duration;
use std::thread;
use std::sync::{Arc};
use std::sync::atomic::{AtomicBool, Ordering};
//use std::str::FromStr;
use std::convert::AsRef;
//use std::collections::HashMap;

//use strum::IntoEnumIterator;
//use mouse_position::mouse_position::{Mouse};
use crate::types::{
    AppEvent, Lang, TTSource, PRNNSource, TranslSource, 
    UIState, UIStateDict,
};

//use crate::utils::bbcode::{dsl_parse};
use crate::utils::helpers::{ui_scale, force_focus};
use crate::utils::widgets::{IconExt};
/*use crate::utils::helpers::{
    borderless_win_handler, 
    borderless_win_frame_handler
};
use crate::utils::widgets::TooltipExt;*/

use super::GLOBAL_SETTINGS;
use super::UICONFIG;
use super::t;
use super::t_s1;

mod dict_popup;
use dict_popup::{DictPopupView};
mod transl_popup;
use transl_popup::{TranslPopupView};
mod main_win;
use main_win::{MainWinView};
pub mod settings_win;
use settings_win::SettingsWinView;

pub struct AppView {
    //app_sender: fltk::app::Sender<AppEvent>,
    pub main_win: MainWinView,
    pub settings_win: Option<SettingsWinView>,
    pub transl_popup: TranslPopupView,
    pub dict_popup: DictPopupView,
    pub src_buf: text::TextBuffer,
    pub src_dict_buf: text::TextBuffer,
    pub translation_buf: text::TextBuffer,
    translation_buf_h: text::TextBuffer,
    pub dict_buf: text::TextBuffer,
    dict_buf_h: text::TextBuffer,
    waiting_buf: text::TextBuffer,
    error_buf: text::TextBuffer,
    //s_buf: text::TextBuffer,
    is_processing: Arc<AtomicBool>,
    is_streaming: Arc<AtomicBool>,
    pub split_view: u8,
    pub split_view_global: u8,

    tts_win: fltk::window::Window,
}

impl AppView {
    pub fn new(app_sender: fltk::app::Sender<AppEvent>) -> Self {

        //let working_dir = std::env::current_dir().unwrap();

        //GLOBAL COLORS
        let win_bg_color = enums::Color::from_hex_str(&GLOBAL_SETTINGS.win_bg_color).unwrap_or(enums::Color::from_hex(0xD6CFC6));
        let win_bg_color_rgb = win_bg_color.to_rgb();
        app::set_background_color(win_bg_color_rgb.0, win_bg_color_rgb.1, win_bg_color_rgb.2);

        let text_bg_color_main = enums::Color::from_hex_str(&GLOBAL_SETTINGS.text_bg_color_main).unwrap_or(enums::Color::from_hex(0xFFFFFF));
        let text_bg_color_main_rgb = text_bg_color_main.to_rgb();
        app::set_background2_color(text_bg_color_main_rgb.0, text_bg_color_main_rgb.1, text_bg_color_main_rgb.2);


        
        let dict_buf = text::TextBuffer::default();
        let dict_buf_h = text::TextBuffer::default();
        let src_buf = text::TextBuffer::default();
        let src_dict_buf = text::TextBuffer::default();
        let translation_buf = text::TextBuffer::default();
        let translation_buf_h = text::TextBuffer::default();
        let waiting_buf = text::TextBuffer::default();
        let error_buf = text::TextBuffer::default();
        //let s_buf = fltk::text::TextBuffer::default();

        ////////////////////---------------BEGIN UI---------------/////////////////////

        let tts_win = {
            let width = 180;
            let item_height = 28;
            let mut items = Vec::new();
            for srvc in GLOBAL_SETTINGS.tts_services.iter() {
                if !srvc.enabled {
                    continue;
                }
                for tts_voice in srvc.voices.iter() {
                    let name = format!("{}-{}", &*srvc.name, tts_voice);
                    items.push((name, srvc.uid.clone(), tts_voice.clone()));
                }
            }
            let total_height = item_height * items.len() as i32 + 4;

            let mut tts_win = fltk::window::Window::new(-500, -500, width, total_height, None);
            tts_win.set_border(false);
            tts_win.set_frame(enums::FrameType::BorderBox);
            tts_win.set_color(enums::Color::from_rgb(245, 245, 245));

            let mut pack = group::Pack::new(2, 2, width - 4, total_height - 4, None);
            pack.set_spacing(0);

            let state = std::rc::Rc::new(std::cell::RefCell::new(TTSMenuState {
                buttons: Vec::with_capacity(items.len()),
                selected: None,
            }));

            for (idx, item) in items.iter().enumerate() {
                let (label, uid, voice) = item.clone();
                let mut btn = fltk::button::Button::new(0, 0, width - 4, item_height, &*label);
                btn.set_frame(enums::FrameType::FlatBox);
                btn.set_color(enums::Color::from_rgb(245, 245, 245));
                btn.set_selection_color(enums::Color::from_rgb(0, 120, 215));
                btn.set_align(enums::Align::Left | enums::Align::Inside);
                btn.clear_visible_focus();

                let state_hover = std::rc::Rc::clone(&state);
                btn.handle(move |_, ev| match ev {
                    enums::Event::Enter => {
                        state_hover.borrow_mut().highlight(Some(idx));
                        true
                    }
                    enums::Event::Leave => {
                        let mut st = state_hover.borrow_mut();
                        if st.selected == Some(idx) {
                            st.highlight(None);
                        }
                        true
                    }
                    _ => false,
                });

                let mut tts_win_clone = tts_win.clone();
                btn.set_callback(move |_| {
                    tts_win_clone.hide();
                    app_sender.send(AppEvent::TTSelectedText(Some(uid.clone()), Some(voice.clone())));
                });

                state.borrow_mut().buttons.push(btn);
            }

            pack.end();
            tts_win.end();

            let state_keys = std::rc::Rc::clone(&state);
            tts_win.handle(move |w, ev| match ev {
                enums::Event::Unfocus => {
                    w.hide();
                    true
                }
                enums::Event::KeyDown => {
                    let key = app::event_key();
                    let count = state_keys.borrow().buttons.len();

                    match key {
                        enums::Key::Escape => {
                            w.hide();
                            true
                        }
                        enums::Key::Down => {
                            let mut st = state_keys.borrow_mut();
                            let next = match st.selected {
                                Some(i) => (i + 1) % count,
                                None => 0,
                            };
                            st.highlight(Some(next));
                            true
                        }
                        enums::Key::Up => {
                            let mut st = state_keys.borrow_mut();
                            let prev = match st.selected {
                                Some(0) | None => count.saturating_sub(1),
                                Some(i) => i - 1,
                            };
                            st.highlight(Some(prev));
                            true
                        }
                        enums::Key::Enter => {
                            let selected_btn = {
                                let st = state_keys.borrow();
                                st.selected.and_then(|i| st.buttons.get(i).cloned())
                            };
                            if let Some(mut btn) = selected_btn {
                                btn.do_callback();
                            }
                            true
                        }
                        _ => false,
                    }
                }
                _ => false,
            });
            tts_win
        };
        

        let mut tooltip_win = fltk::window::OverlayWindow::default().with_size(ui_scale(160), ui_scale(20));
        let mut tooltip_text = fltk::frame::Frame::default().size_of_parent().center_of_parent();
        tooltip_text.set_frame(fltk::enums::FrameType::BorderBox);
        tooltip_text.set_color(fltk::enums::Color::from_rgb(255, 255, 191));
        tooltip_text.set_label("");
        tooltip_win.end();
        tooltip_win.set_border(false);
        tooltip_win.set_override();
        tooltip_win.hide();

        let mut main_win = MainWinView::new(app_sender);
        let settings_win = None;
        let dict_popup = DictPopupView::new(app_sender, main_win.window.clone(), tooltip_win.clone(), tooltip_text.clone());
        let mut transl_popup = TranslPopupView::new(app_sender, main_win.window.clone(), dict_popup.window.clone(), tooltip_win.clone(), tooltip_text.clone());
        

        transl_popup.txt_src_popup.set_buffer(src_buf.clone());
        main_win.main_src_txt.set_buffer(src_buf.clone());
        main_win.txt_main.set_buffer(translation_buf.clone());
        main_win.txt_dict_main.set_buffer(dict_buf.clone());

        ////////////////////---------------END UI---------------/////////////////////

        AppView {
            //app_sender,
            dict_popup,
            transl_popup,
            main_win,
            settings_win,
            src_buf,
            dict_buf,
            dict_buf_h,
            src_dict_buf,
            translation_buf,
            translation_buf_h,
            
            waiting_buf,
            error_buf,
            //s_buf,

            is_processing: Arc::new(AtomicBool::new(false)),
            is_streaming: Arc::new(AtomicBool::new(false)),
            split_view: 1,
            split_view_global: 0,
            
            tts_win
        }
    }

    pub fn show_tts_menu(&mut self) {
        let (mouse_x, mouse_y) = app::get_mouse();
        self.tts_win.set_pos(mouse_x, mouse_y);
        self.tts_win.show();
        app::flush();
        //app::check();

        #[cfg(target_os = "windows")]
        force_focus(&self.tts_win);
    }
    
    pub fn set_waiting(&mut self, text: Option<String>, is_dict: bool, show_stop_btn: bool) {
        self.is_processing.store(true, Ordering::Relaxed);
        if show_stop_btn {
            self.transl_popup.stop_button.show();
        }
        if !is_dict {
            self.transl_popup.txt_popup.set_buffer(self.waiting_buf.clone());
            self.main_win.txt_main.set_buffer(self.waiting_buf.clone());
            self.run_anim(text, self.transl_popup.title_frame.clone());
        } else {
            self.dict_popup.txt_popup_dict.set_buffer(self.waiting_buf.clone());
            self.main_win.txt_dict_main.set_buffer(self.waiting_buf.clone());
            self.run_anim(text, self.dict_popup.title_frame_dict.clone());
        }
        
    }

    pub fn set_waiting_with_stream(&mut self, is_dict: bool) {
        self.is_streaming.store(true, Ordering::Relaxed);
        self.transl_popup.stop_button.show();
        self.recalc_layout(self.transl_popup.window.clone());
        //win.redraw();

        self.waiting_buf.set_text("");
        let style_a = fltk::text::StyleTableEntryExt {
            color: fltk::enums::Color::Black,
            font: fltk::enums::Font::Helvetica,
            size: GLOBAL_SETTINGS.text_font_size,// - 1,
            attr: fltk::text::TextAttr::BgColor,
            bgcolor: enums::Color::from_hex(0xFFEF00),
        };

        if !is_dict {
            self.transl_popup.txt_popup.set_buffer(self.waiting_buf.clone());
            self.main_win.txt_main.set_buffer(self.waiting_buf.clone());

            self.transl_popup.txt_popup.unset_highlight_data(None);
            self.transl_popup.txt_popup.set_highlight_data_ext(self.translation_buf_h.clone(), vec![style_a]);
            self.main_win.txt_main.unset_highlight_data(None);
            self.main_win.txt_main.set_highlight_data_ext(self.translation_buf_h.clone(), vec![style_a]);
        } else {
            self.dict_popup.txt_popup_dict.set_buffer(self.waiting_buf.clone());
            self.main_win.txt_dict_main.set_buffer(self.waiting_buf.clone());

            self.dict_popup.txt_popup_dict.unset_highlight_data(None);
            self.dict_popup.txt_popup_dict.set_highlight_data_ext(self.dict_buf_h.clone(), vec![style_a]);
            self.main_win.txt_dict_main.unset_highlight_data(None);
            self.main_win.txt_dict_main.set_highlight_data_ext(self.dict_buf_h.clone(), vec![style_a]);
        }
        //self.run_anim(text);
    }

    pub fn append_to_stream_buf(&mut self, text: &str) {
        self.waiting_buf.append(text);
        self.translation_buf_h.append(&"A".repeat(text.len()));
        //let total_lines = self.waiting_buf.count_lines(0, self.waiting_buf.length());
        self.transl_popup.txt_popup.scroll(1_000_000, 0);
        self.main_win.txt_main.scroll(1_000_000, 0);
    }
    pub fn clear_highlights(&mut self) {
        self.translation_buf_h.set_text("");
        self.dict_popup.txt_popup_dict.unset_highlight_data(None);
        self.main_win.txt_dict_main.unset_highlight_data(None);
    }

    pub fn recalc_layout(&mut self, mut win: fltk::window::DoubleWindow) {
        let w = win.width();
        let h = win.height();
        win.resize(win.x(), win.y(), w + 1, h);
        win.resize(win.x(), win.y(), w, h);
    }

    pub fn set_ready(&mut self, error: Option<String>, is_dict: bool) {
        dprintln!("set_ready");
        self.is_processing.store(false, Ordering::Relaxed);
        self.is_streaming.store(false, Ordering::Relaxed);
        //self.transl_popup.stop_button.hide();
        self.recalc_layout(self.transl_popup.window.clone());
        
        //self.transl_popup.win_popup.redraw();
        if let Some(err) = error {
            self.set_error(err.as_str(), is_dict);
            self.main_win.status_frame_main.set_label(err.as_str());
            //TODO: check src_text
        } else if !is_dict {
            self.transl_popup.txt_popup.set_buffer(self.translation_buf.clone());
            self.main_win.txt_main.set_buffer(self.translation_buf.clone());
            self.transl_popup.txt_popup.set_text_color(fltk::enums::Color::Black);
            self.main_win.txt_main.set_text_color(fltk::enums::Color::Black);         
        } else {
            self.dict_popup.txt_popup_dict.set_buffer(self.dict_buf.clone());
            self.main_win.txt_dict_main.set_buffer(self.dict_buf.clone());
            self.dict_popup.txt_popup_dict.set_text_color(fltk::enums::Color::Black);
            self.main_win.txt_dict_main.set_text_color(fltk::enums::Color::Black);
        }
    }
    pub fn set_error(&mut self, text: &str, is_dict: bool) {
        self.error_buf.set_text(text);
        if !is_dict {
            self.transl_popup.txt_popup.set_buffer(self.error_buf.clone());
            self.main_win.txt_main.set_buffer(self.error_buf.clone());
            self.transl_popup.txt_popup.set_text_color(fltk::enums::Color::Red);
            self.main_win.txt_main.set_text_color(fltk::enums::Color::Red);
        } else {
            self.dict_popup.txt_popup_dict.set_buffer(self.error_buf.clone());
            self.main_win.txt_dict_main.set_buffer(self.error_buf.clone());
            self.dict_popup.txt_popup_dict.set_text_color(fltk::enums::Color::Red);
            self.main_win.txt_dict_main.set_text_color(fltk::enums::Color::Red);
        }
    }

    pub fn clear_ui(&mut self, is_dict: bool) {
        dprintln!("clear_ui");
        self.set_status("", false, false);
        if !is_dict {
            self.transl_popup.title_frame.set_label("");
            self.translation_buf.set_text("");
        } else {
            self.dict_popup.title_frame_dict.set_label("");
            self.dict_buf.set_text("");
        }
    }
    

    pub fn update_ui(
        &mut self,
        state: UIState,
        is_new_source: bool
    ) {
        self.clear_highlights();
        dprintln!("update_ui");
        let UIState {src_text, tr_uid, translator, src, target, translation_text, is_fav} = state;

        if is_new_source {
            self.src_buf.set_text(format!("{}\n", src_text).as_str()); //new line is req bc fltk widget bug
            self.transl_popup.src = src_text;
            self.transl_popup.set_last_tts_path(None);
        } else if src_text != self.transl_popup.src {
            return;
        }
        //self.transl_popup.txt_src_popup.adjust_height_in_flex();

        if let Some(ref uid) = tr_uid && let Some(ref name) = translator {
            self.set_translator(name, uid);
        }
        
        if let Some(t_text) = translation_text {
            let t_text = format!("{}\n", t_text);
            //let mut sbuf = fltk::text::TextBuffer::default();

            self.transl_popup.txt_popup.unset_highlight_data(None);
            self.main_win.txt_main.unset_highlight_data(None);

            let is_md = if let Some(ref uid) = tr_uid && let Some(t) = GLOBAL_SETTINGS.translators.iter().find(|tr| tr.uid == *uid) {
                t.markdown
            } else {
                false
            };

            if is_md {
                let (fin_text, fin_style, styles) = crate::utils::highlight_data_gen::from_md(&t_text);
                self.translation_buf_h.set_text(&fin_style);
                self.transl_popup.txt_popup.set_highlight_data_ext(self.translation_buf_h.clone(), styles.clone());
                self.main_win.txt_main.set_highlight_data_ext(self.translation_buf_h.clone(), styles);
                self.translation_buf.set_text(&fin_text);
            } else {
                self.translation_buf.set_text(&t_text);
            }
            self.set_ready(None, false);
            //self.app_sender.send(AppEvent::SetReady(None, false));
            self.transl_popup.txt_popup.scroll(0, 0);
            self.main_win.txt_main.scroll(0, 0);
        }

        if let Some(lang_from) = src 
        && let Some(lang_to) = target 
        && let Some(translator_name) = translator {
            let title_text = format!("{}->{} ({})", lang_from.name(), lang_to.name(), translator_name);
            let mut f = self.transl_popup.title_frame.clone();
            fltk::app::add_timeout3(0.1, move |_| {
                f.set_label(&title_text);
            });
        }

        if let Some(is_fav) = is_fav {
            let working_dir = std::env::current_dir().unwrap();
            if is_fav {
                if let Ok(image) = PngImage::load(working_dir.join(r"icons\fav_filled.png").to_str().unwrap_or("")) {
                    self.transl_popup.fav_button.set_image(Some(image.clone()));
                    self.main_win.fav_button_main.set_image(Some(image));
                    self.main_win.fav_button_main.set_label(t!(remove_from_fav));
                }
            } else {
                if let Ok(image) = PngImage::load(working_dir.join(r"icons\fav.png").to_str().unwrap_or("")) {
                    self.transl_popup.fav_button.set_image(Some(image.clone()));
                    self.main_win.fav_button_main.set_image(Some(image));
                    self.main_win.fav_button_main.set_label(t!(add_to_fav));
                }
            }
        }
        
        app::redraw();
        app::awake();
    }

    pub fn update_ui_dict(&mut self, state: UIStateDict, is_new_source: bool) {
        self.clear_highlights();
        dprintln!("update_ui {is_new_source}");
        let UIStateDict {src_id, src_text_dict, dict_uid, dict_name, src, target, dict_text, is_fav} = state;

        if is_new_source {
            self.src_dict_buf.set_text(format!("{}\n", src_text_dict).as_str()); //new line is req bc fltk widget bug
            self.dict_popup.src_dict = src_text_dict;
            self.dict_popup.prnn_index = -1;
            self.dict_popup.set_last_prnn_path(None);
            self.dict_popup.txt_src_popup_dict.set_value(&self.dict_popup.src_dict);
        } else if src_text_dict != self.dict_popup.src_dict {
            return;
        }

        let _ = src_id;
        
        if let Some(uid) = dict_uid && let Some(ref name) = dict_name {
            self.set_dict(name, &uid);
        }

        if let Some(dict_text) = dict_text {
            self.set_ready(None, true);
            //let mut sbuf = fltk::text::TextBuffer::default();
            let (fin_text, fin_style, styles) = crate::utils::highlight_data_gen::from_bbcode(&dict_text);

            self.dict_buf.set_text(&fin_text);
            self.dict_buf_h.set_text(&fin_style);
            
            self.dict_popup.txt_popup_dict.unset_highlight_data(None);
            self.dict_popup.txt_popup_dict.set_highlight_data_ext(self.dict_buf_h.clone(), styles.clone());

            self.main_win.txt_dict_main.unset_highlight_data(None);
            self.main_win.txt_dict_main.set_highlight_data_ext(self.dict_buf_h.clone(), styles);
        }

        //let from = LangNames::from_str(src.as_ref()).unwrap_or(LangNames::En);
        //let to = LangNames::from_str(target.as_ref()).unwrap_or(LangNames::En);
        //let title_text = format!("{}->{} ({})", from.as_ref(), to.as_ref(), dict_name);

        if let Some(dict_name) = dict_name {
            let mut title_text = format!("\"{}\" - {}", self.dict_popup.src_dict, dict_name);
            if src.is_some() || target.is_some() {
                title_text.push_str(" (");
                if let Some(src) = src {
                    title_text.push(' ');
                    title_text.push_str(src.as_ref());
                }
                if let Some(target) = target {
                    title_text.push_str("->");
                    title_text.push_str(target.as_ref());
                }
                title_text.push(')');
            }
            self.dict_popup.title_frame_dict.set_label(&title_text);
        }

        if let Some(is_fav) = is_fav {
            let working_dir = std::env::current_dir().unwrap();
            if is_fav {
                if let Ok(image) = PngImage::load(working_dir.join(r"icons\fav_filled.png").to_str().unwrap_or("")) {
                    self.dict_popup.fav_button_dict.set_image(Some(image));
                }
            } else {
                if let Ok(image) = PngImage::load(working_dir.join(r"icons\fav.png").to_str().unwrap_or("")) {
                    self.dict_popup.fav_button_dict.set_image(Some(image));
                }
            }
        }

        app::redraw();
        app::awake();
    }


    fn run_anim(&mut self, text: Option<String>, mut frame: fltk::frame::Frame) {
        let arr_title = ["/ ", "--", "\\ ", "| ", "/ ", "--"];
        let arr = if text.is_some() {
            [".  ", ".. ", "...", " ..", "  .", "   "]
        } else {
            ["/", "--", "\\", "|", "/", "--"]
        };
        let mut txt: String = "".to_string();
        if let Some(t) = text {
            txt = t;
        }

        let is_processing_clone = Arc::clone(&self.is_processing);
        let is_streaming_clone = Arc::clone(&self.is_streaming);
        let mut txt_buf_clone = self.waiting_buf.clone();
        //let mut label_clone = self.transl_popup.title_frame.clone();
        std::thread::spawn({
            move || {
                dprintln!("---animation loop start---");
                let mut is_processing_n = 0;
                while is_processing_clone.load(Ordering::Relaxed) {
                    is_processing_n += 1;
                    if is_processing_n > 4 {
                        is_processing_n = 0;
                    }
                    if is_streaming_clone.load(Ordering::Relaxed) {
                        frame.set_label(arr_title[is_processing_n]);
                    } else {
                        txt_buf_clone.set_text(format!("{txt}{}", arr[is_processing_n]).as_str());
                    }
                    app::awake();
                    thread::sleep(Duration::from_millis(100));
                }
                dprintln!("---animation loop stop---");
            }
        });
    }

    pub fn set_tts_browser_data(&mut self, data: Vec<TTSource>) {
        self.main_win.tts_browser.clear();
        for item in data {
            self.main_win.tts_browser.add_with_data(item.voice.as_ref(), item.path);
        }
    }
    pub fn set_dict_assets_browser_data(&mut self, data: Vec<PRNNSource>) {
        self.main_win.dict_assets_browser.clear();
        for item in data {
            let name = format!("{}: {}", item.service, item.path);
            self.main_win.dict_assets_browser.add_with_data(&name, item.path);
        }
    }

    pub fn update_history_browser(&mut self, data: Vec<TranslSource>) {
        self.main_win.transl_browser.clear();
        for item in data {
            self.main_win.transl_browser.add_with_data(item.text.as_str(), item.id);
        }
        
    }
    pub fn update_fav_browser(&mut self, data: Vec<TranslSource>) {
        self.main_win.fav_browser.clear();
        for item in data {
            self.main_win.fav_browser.add_with_data(item.text.as_str(), item.id);
        }
    }

    pub fn set_status(&mut self, text: &str, is_error: bool, is_dict: bool) {
        //self.status_frame.set_label(text);
        //self.status_frame_dict.set_label(text);
        self.main_win.status_frame_main.set_label(text);
        if is_error {
            self.set_error(text, is_dict);
            //TODO: check src_text
        }
        app::redraw();
        app::awake();
    }

    pub fn update_split_view(&mut self, is_global: bool) {
        let flag = if is_global { self.split_view_global } else { self.split_view };
        if flag == 1 {
            self.transl_popup.txt_src_popup.show();
            self.transl_popup.flex_divider.show();
            self.transl_popup.split_view_button.set(true);
            self.transl_popup.split_view_button.set_png_icon("split_v");

            self.transl_popup.flex_textarea.set_type(fltk::group::FlexType::Row);
            self.transl_popup.flex_divider.set_type(fltk::group::FlexType::Row);
            self.transl_popup.flex_divider_buttons.set_type(fltk::group::FlexType::Column);
        } else if flag == 2 {
            self.transl_popup.txt_src_popup.show();
            self.transl_popup.flex_divider.show();
            self.transl_popup.split_view_button.set(true);
            self.transl_popup.split_view_button.set_png_icon("split_h");

            self.transl_popup.flex_textarea.set_type(fltk::group::FlexType::Column);
            self.transl_popup.flex_divider.set_type(fltk::group::FlexType::Column);
            self.transl_popup.flex_divider_buttons.set_type(fltk::group::FlexType::Row);
        } else {
            self.transl_popup.txt_src_popup.hide();
            self.transl_popup.flex_divider.hide();
            self.transl_popup.split_view_button.set(false);
            self.transl_popup.split_view_button.set_png_icon("split_v");
        }
        self.transl_popup.flex_textarea.fixed(&self.transl_popup.flex_divider, ui_scale(25));
        self.transl_popup.flex_divider.fixed(&self.transl_popup.flex_divider_buttons, ui_scale(25));
        self.transl_popup.flex_divider_buttons.fixed(&self.transl_popup.translate_button, ui_scale(25));

        self.recalc_layout(self.transl_popup.window.clone());
        //self.transl_popup.flex_textarea.recalc();
        //self.transl_popup.flex_divider.layout();
        //self.transl_popup.win_popup.redraw();
    }

    pub fn set_src_lang(&mut self, from: Lang) {
        if let Some(item) = self.main_win.lang_choice_from.find_item(from.name()) {
            self.main_win.lang_choice_from.set_item(&item);
        }
    }
    pub fn set_target_lang(&mut self, to: Lang) {
        if let Some(item) = self.main_win.lang_choice_to.find_item(to.name()) {
            self.main_win.lang_choice_to.set_item(&item);
        }
    }
    pub fn set_translator(&mut self, name: &str, uid: &str) {
        if let Some(item) = self.main_win.transl_choice.find_item(name) {
            self.main_win.transl_choice.set_item(&item);
        }
        
        for (key, value) in &mut self.transl_popup.translator_buttons{
            if key == uid {
                value.set(true);
            } else {
                value.set(false);
            }
        }
    }
    pub fn set_dict(&mut self, name: &str, uid: &str) {
        if let Some(item) = self.main_win.dict_choice.find_item(name) {
            self.main_win.dict_choice.set_item(&item);
        }
        for (key, value) in &mut self.dict_popup.dict_buttons{
            if key == uid {
                value.set(true);
            } else {
                value.set(false);
            }
        }
    }
    pub fn set_tts_engine(&mut self, tts: &str, voice: &str) {
        let name = format!("{}-{}", tts, voice);
        if let Some(item) = self.main_win.tts_choice.find_item(&name) {
            self.main_win.tts_choice.set_item(&item);
        }
    }
    pub fn set_prnn_service(&mut self, prnn: &str) {
        if let Some(item) = self.main_win.prnn_choice.find_item(prnn) {
            self.main_win.prnn_choice.set_item(&item);
        }
    }

    pub fn show_popup(&mut self, show_dict: bool, mut hotspot: bool) {
        let win = if show_dict { &mut self.dict_popup.window } else { &mut self.transl_popup.window };
        if win.shown() {
             hotspot = false
        } else {
            win.hide();
            win.show();
        }

        let mut scale = win.pixels_per_unit();
        if hotspot {
            let position = app::get_mouse();
            let monitor_idx = app::screen_num(position.0, position.1);
            /*let rect = if let Ok(r) = app::Screen::xywh_num(monitor_idx) {
                r
            } else {
                app::Screen::xywh_mouse()
            };*/
            let rect = app::Screen::xywh_mouse();
            
            scale = app::screen_scale(monitor_idx);
            //let screen_w = rect.w;
            //let screen_h = rect.h;
            let max_x = rect.x + rect.w - win.w();
            let max_y = rect.y + rect.h - win.h();
            if max_x < rect.x || max_y < rect.y {
                win.set_pos(rect.x, rect.y);
            } else {
                let x = position.0.clamp(rect.x, max_x);
                let y = position.1.clamp(rect.y, max_y);

                if scale != 1.0 {
                    win.set_pos(rect.x, rect.y);
                    app::flush();
                    let w = win.w();
                    let h = win.h();
                    win.resize(x, y, w + 1, h);
                    win.resize(x, y, w, h);
                } else {
                    win.set_pos(x, y);
                }
            }
        }

        
        let mut win_clone = win.clone();
        fltk::app::add_timeout3(0.1, move |_| {
            win_clone.set_on_top();
            let _ = win_clone.take_focus();
            if scale != 1.0 {
                win_clone.redraw();
                //app::flush();
            }
        });
    }
    
}

struct TTSMenuState {
    buttons: Vec<fltk::button::Button>,
    selected: Option<usize>,
}

impl TTSMenuState {
    fn highlight(&mut self, new_idx: Option<usize>) {
        let bg_normal = enums::Color::from_rgb(245, 245, 245);
        let bg_hover = enums::Color::from_rgb(220, 235, 250);

        if let Some(old) = self.selected && let Some(btn) = self.buttons.get_mut(old) {
            btn.set_color(bg_normal);
            btn.redraw();
        }

        self.selected = new_idx;
        if let Some(new) = self.selected && let Some(btn) = self.buttons.get_mut(new) {
            btn.set_color(bg_hover);
            btn.redraw();
        }
    }
}