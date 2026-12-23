//use debug_print::{debug_println as dprintln};
use fltk::{
    prelude::*,
    window,
    window::DoubleWindow,
    text,
    enums,
    button,
    group,
    //image::PngImage,
    image::IcoImage,
    frame::Frame,
    input::Input,
};

use std::rc::Rc;
use std::cell::RefCell;
use std::str::FromStr;
use std::convert::AsRef;
use std::collections::HashMap;

use strum::IntoEnumIterator;
//use mouse_position::mouse_position::{Mouse};
use crate::types::{
    AppEvent, Lang, BLWCoords
};

use crate::utils::helpers::{
    borderless_win_handler, 
    borderless_win_frame_handler,
    ui_scale
};
use crate::utils::widgets::IconExt;
use crate::utils::widgets::TooltipExt;

use super::GLOBAL_SETTINGS;
use super::UICONFIG;
use super::t;


pub struct DictPopupView {
    pub txt_src_popup_dict: Input,
    pub txt_popup_dict: text::TextDisplay,
    pub title_frame_dict: Frame,
    pub src_dict: String,
    pub prnn_index: i32,

    pub window: DoubleWindow,

    pub dict_buttons: HashMap<String, fltk::button::RadioButton>,
    pub fav_button_dict: button::Button,
    pub last_prnn_path: Rc<RefCell<Option<String>>>,
    pub history_btns: Option<(button::Button, button::Button)>,
}

impl DictPopupView {
    pub fn new(app_sender: fltk::app::Sender<AppEvent>, main_win: DoubleWindow, tooltip_win: fltk::window::OverlayWindow, tooltip_text: fltk::frame::Frame) -> Self {

        let working_dir = std::env::current_dir().unwrap();
        let text_bg_color_popup = enums::Color::from_hex_str(&GLOBAL_SETTINGS.text_bg_color_popup).unwrap_or(enums::Color::from_hex(0xF0F0F0));

    	////////////////////---------------BEGIN DICT POPUP WIN---------------/////////////////////
        let mut window = window::Window::default().with_size(ui_scale(450), ui_scale(200));
        let mut frame_wrapper_dict = group::Flex::default().column().size_of_parent();

        frame_wrapper_dict.set_margins(ui_scale(3),ui_scale(3),ui_scale(3),ui_scale(3));
        let mut frame_dict = group::Flex::default().column();
        frame_dict.set_spacing(ui_scale(3));
        frame_dict.set_frame(fltk::enums::FrameType::EngravedBox);

        ////////////////////---------------TITLEBAR---------------/////////////////////
        let mut flex_titlebar_dict = group::Flex::default().row();//.below_of(&txt, 10);

        flex_titlebar_dict.set_margins(ui_scale(2),ui_scale(2),ui_scale(3),0);
        flex_titlebar_dict.set_pad(ui_scale(5));
        let mut close_button_dict = button::Button::new(ui_scale(5), ui_scale(5), ui_scale(18), ui_scale(18), "");
        close_button_dict.set_png_icon("close");
        //close_button_dict.set_tooltip(t!(close));
        close_button_dict.with_overlay_tooltip(&tooltip_win, &tooltip_text, t!(close));
        
        let history_btns = if GLOBAL_SETTINGS.show_history_btns {
            let _space_btn_0 = Frame::default();
            flex_titlebar_dict.fixed(&_space_btn_0, ui_scale(1));
            
            let mut prev_button = button::Button::new(ui_scale(5), ui_scale(5), ui_scale(18), ui_scale(18), "");
            prev_button.set_png_icon("prev");
            //prev_button.with_overlay_tooltip(&tooltip_win, &tooltip_text, t!(replace));
            flex_titlebar_dict.fixed(&prev_button, ui_scale(18));
            prev_button.set_callback({
                let s = app_sender;
                move |_| {
                    s.send(AppEvent::Previous(true));
                }
            });
            let mut next_button = button::Button::new(ui_scale(5), ui_scale(5), ui_scale(18), ui_scale(18), "");
            next_button.set_png_icon("next");
            //next_button.with_overlay_tooltip(&tooltip_win, &tooltip_text, t!(replace));
            flex_titlebar_dict.fixed(&next_button, ui_scale(18));
            next_button.set_callback({
                let s = app_sender;
                move |_| {
                    s.send(AppEvent::Next(true));
                }
            });
            next_button.deactivate();
            Some((prev_button, next_button))
        } else {
            None
        };
        
        let mut title_frame_dict = Frame::default().with_label("").with_align(fltk::enums::Align::Right);
        title_frame_dict.set_label_size(GLOBAL_SETTINGS.ui_font_size);
        let _status_s_frame = Frame::default();

        let mut fav_button_dict = button::Button::new(ui_scale(51), ui_scale(5), ui_scale(18), ui_scale(18), "");
        fav_button_dict.set_png_icon("fav");
        //fav_button_dict.set_tooltip(t!(add_to_fav));
        fav_button_dict.with_overlay_tooltip(&tooltip_win, &tooltip_text, t!(add_to_fav));

        let mut refresh_button_dict = button::Button::new(ui_scale(51), ui_scale(5), ui_scale(18), ui_scale(18), "");
        refresh_button_dict.set_png_icon("refresh");
        //refresh_button_dict.set_tooltip(t!(refresh));
        refresh_button_dict.with_overlay_tooltip(&tooltip_win, &tooltip_text, t!(refresh));

        let mut lng_menu_button_wrapper_dict = button::Button::new(ui_scale(51), ui_scale(5), ui_scale(18), ui_scale(18), "");
        lng_menu_button_wrapper_dict.set_png_icon("settings");
        //lng_menu_button_wrapper_dict.set_tooltip(t!(lang));
        //lng_menu_button_wrapper_dict.with_overlay_tooltip(&tooltip_win, &tooltip_text, t!(lang));
        let mut lng_menu_button_dict = fltk::menu::MenuButton::default();//.with_type(fltk::menu::MenuButtonType::Popup3);

        let mut prnn_button_dict_wrapper = button::Button::new(ui_scale(51), ui_scale(5), ui_scale(18), ui_scale(18), "");
        prnn_button_dict_wrapper.set_png_icon("audio");
        let mut prnn_button_dict = fltk::menu::MenuButton::default();
        //prnn_button_dict_wrapper.with_overlay_tooltip(&tooltip_win, &tooltip_text, t!(pronunciation));

        
        let mut open_button_dict = button::Button::new(ui_scale(51), ui_scale(5), ui_scale(18), ui_scale(18), "");
        open_button_dict.set_png_icon("open");
        //open_button_dict.set_tooltip(t!(open_main_win));
        open_button_dict.with_overlay_tooltip(&tooltip_win, &tooltip_text, t!(open_main_win));

        flex_titlebar_dict.fixed(&close_button_dict, ui_scale(18));
        flex_titlebar_dict.fixed(&title_frame_dict, ui_scale(1));
        flex_titlebar_dict.fixed(&fav_button_dict, ui_scale(18));
        flex_titlebar_dict.fixed(&lng_menu_button_wrapper_dict, ui_scale(18));
        flex_titlebar_dict.fixed(&prnn_button_dict_wrapper, ui_scale(18));
        flex_titlebar_dict.fixed(&refresh_button_dict, ui_scale(18));
        flex_titlebar_dict.fixed(&open_button_dict, ui_scale(18));

        frame_dict.fixed(&flex_titlebar_dict, ui_scale(20));
        flex_titlebar_dict.end();
        ////////////////////---------------END TITLEBAR---------------/////////////////////

        ////////////////////---------------FLEXBOX1---------------/////////////////////
        let mut flex_dict = group::Flex::default().column();
        flex_dict.set_margins(0, 0, 0, 0);
        flex_dict.set_spacing(ui_scale(1));
        
        /////TEXTAREA
        //let src_dict_buf = text::TextBuffer::default();
        
        let mut txt_src_wrapper = group::Flex::default().row();
        txt_src_wrapper.set_spacing(0);
        let mut txt_src = Input::default();
        txt_src.set_trigger(enums::CallbackTrigger::EnterKey);
        txt_src.set_callback({
            let s = app_sender;
            let txt_src = txt_src.clone();
            move |_w| {
                let text = txt_src.value();
                s.send(AppEvent::RequestDictEntry(Some(text), false, false, true));
            }
        });

        let mut txt_src_btn = button::Button::new(0, 0, ui_scale(25), ui_scale(25), "@returnarrow");
        //txt_src_btn.set_png_icon("fav");
        txt_src_btn.set_frame(fltk::enums::FrameType::FlatBox);
        txt_src_btn.set_down_frame(fltk::enums::FrameType::DownBox);
        txt_src_btn.set_callback({
            let s = app_sender;
            let txt_src = txt_src.clone();
            move |_b| {
                let text = txt_src.value();
                s.send(AppEvent::RequestDictEntry(Some(text), false, false, true));
            }
        });

        flex_dict.fixed(&txt_src_wrapper, ui_scale(25));
        txt_src_wrapper.fixed(&txt_src_btn, ui_scale(25));
        //txt_src.set_text_size(GLOBAL_SETTINGS.text_font_size);
        //txt_src.set_color(text_bg_color_popup);
        txt_src.set_frame(fltk::enums::FrameType::FlatBox);
        //txt_src.wrap_mode(text::WrapMode::AtBounds, 0);
        txt_src_wrapper.end();
        
        let mut txt_dict = text::TextDisplay::default();
        txt_dict.set_text_size(GLOBAL_SETTINGS.text_font_size);
        txt_dict.set_color(text_bg_color_popup);
        txt_dict.set_frame(fltk::enums::FrameType::FlatBox);
        //txt_dict.set_buffer(dict_buf.clone());
        txt_dict.wrap_mode(text::WrapMode::AtBounds, 0);

        let _space_d = Frame::default();
        flex_dict.fixed(&_space_d, ui_scale(7));
        /////-----BEGIN FLEX INNER (DICT BUTTONS)-----/////
        let mut flex2_dict = group::Flex::default().column();
        flex2_dict.set_spacing(5);

        let mut flex_buttons_wrapper_dict = group::Flex::default().column();
        flex_buttons_wrapper_dict.set_margins(ui_scale(15), 0, ui_scale(15), 0);
        let flex_buttons_dict = group::Flex::default().row();

        let mut dict_buttons: HashMap<String, fltk::button::RadioButton> = HashMap::new();
        let btn_n = GLOBAL_SETTINGS.dictionaries.iter().filter(|s| s.enabled).count();
        for qwe in GLOBAL_SETTINGS.dictionaries.iter() {
            if !qwe.enabled {
                continue;
            }
            let mut button = button::RadioButton::new(0, 0, ui_scale(180), ui_scale(25), &*qwe.name);
            //dprintln!("{}", icon_path);            
            let icon_path = if qwe.service_type == crate::settings::ServiceType::QTranslate {
                format!(r"extensions/qtranslate/Services/{}/Service.ico", qwe.uid)
            } else {
                format!(r"icons/{}.ico", qwe.uid)
            };
            //dprintln!("{}", icon_path);
            if btn_n > 5 {
                button.set_align(fltk::enums::Align::Left | fltk::enums::Align::Inside | fltk::enums::Align::ImageNextToText | fltk::enums::Align::Clip);
            } else {
                button.set_align(fltk::enums::Align::Inside | fltk::enums::Align::ImageNextToText | fltk::enums::Align::Clip);
            }
            if let Ok(image) = IcoImage::load(working_dir.join(&icon_path).to_str().unwrap_or("")) {
                button.set_image(Some(image));
            } else if let Ok(image) = IcoImage::load(working_dir.join(format!(r"icons/{}.ico", qwe.service_type)).to_str().unwrap_or("")) {
                button.set_image(Some(image));
            }
            if qwe.uid == UICONFIG.selected_dict {
                button.set(true);
            }
            button.set_callback({
                let s = app_sender;
                move |_b| {
                    s.send(AppEvent::SetDict(qwe.uid.clone()));
                    s.send(AppEvent::RequestDictEntry(None, false, false, false));
                }
            });
            dict_buttons.insert(qwe.uid.clone(), button);
        }

        flex_buttons_dict.end();
        flex2_dict.fixed(&flex_buttons_wrapper_dict, ui_scale(25));
        flex_buttons_wrapper_dict.end();
        
        flex_dict.fixed(&flex2_dict, ui_scale(31));
        flex2_dict.end();
        /////-----END FLEX INNER (DICT BUTTONS)-----/////
        
        flex_dict.end();
        ////////////////////---------------END FLEXBOX1---------------/////////////////////
        
        frame_dict.end();
        frame_wrapper_dict.end();
        window.make_resizable(true);
        window.set_border(false);
        window.set_frame(fltk::enums::FrameType::UpBox);
        window.resizable(&window);
        window.size_range(ui_scale(400), ui_scale(150), 0 ,0);

        window.end();
        ////////////////////---------------END POPUP WIN---------------/////////////////////



        lng_menu_button_dict.add(
                "From:",
                fltk::enums::Shortcut::None,
                fltk::menu::MenuFlag::Inactive,
                |_| {}
        );

        for item in &GLOBAL_SETTINGS.pinned_src_languages {
            let lng = Lang::from_str(item).unwrap_or(Lang::En);
            let name_from = format!("&{}", lng.name());
            lng_menu_button_dict.add(
                name_from.as_ref(),
                fltk::enums::Shortcut::None,
                fltk::menu::MenuFlag::Normal,
                {
                    let s = app_sender;
                    move |_b| {
                        s.send(AppEvent::SetSrcLang(lng.clone()));
                        s.send(AppEvent::RequestDictEntry(None, false, false, false));
                    }
                },
            );
        }
        
        for lng in Lang::iter() {
            let name_from = format!("All (source)/{}", lng.name());
            lng_menu_button_dict.add(
                name_from.as_ref(),
                fltk::enums::Shortcut::None,
                fltk::menu::MenuFlag::Normal,
                {
                    let s = app_sender;
                    move |_b| {
                        s.send(AppEvent::SetSrcLang(lng.clone()));
                        s.send(AppEvent::RequestDictEntry(None, false, false, false));
                    }
                },
            );
        };

        lng_menu_button_dict.add(
                "To:",
                fltk::enums::Shortcut::None,
                fltk::menu::MenuFlag::Inactive,
                |_| {}
        );


    	for item in &GLOBAL_SETTINGS.pinned_target_languages {
            let lng = Lang::from_str(item).unwrap_or(Lang::Ru);
            let name_to = format!("&{} ", lng.name());
            lng_menu_button_dict.add(
                name_to.as_ref(),
                fltk::enums::Shortcut::None,
                fltk::menu::MenuFlag::Normal,
                {
                    let s = app_sender;
                    move |_b| {
                        s.send(AppEvent::SetTargetLang(lng.clone()));
                        s.send(AppEvent::RequestDictEntry(None, false, false, false));
                    }
                },
            );
        }
        for lng in Lang::iter() {
            let name_to = format!("All (target)/{}", lng.name());
            lng_menu_button_dict.add(
                name_to.as_ref(),
                fltk::enums::Shortcut::None,
                fltk::menu::MenuFlag::Normal,
                {
                    let s = app_sender;
                    move |_b| {
                        s.send(AppEvent::SetTargetLang(lng.clone()));
                        s.send(AppEvent::RequestDictEntry(None, false, false, false));
                    }
                },
            );
        };

        lng_menu_button_dict.hide();
        lng_menu_button_wrapper_dict.set_callback(move |b| {
            if let Some(item) = lng_menu_button_dict.menu()
                && let Some(mut selected) = item.popup(b.x(), b.y() + b.h()) {
                    selected.do_callback(&lng_menu_button_dict); 
            }
        });

        for src in GLOBAL_SETTINGS.prnn_services.iter() {
            if !src.enabled {
                continue;
            }
            let name = (*src.name).to_string();
            prnn_button_dict.add(
                &name,
                fltk::enums::Shortcut::None,
                fltk::menu::MenuFlag::Normal,
                {
                    let s = app_sender;
                    move |_b| {
                        s.send(AppEvent::SetPRNNEngine(src.uid.clone()));
                        s.send(AppEvent::PRNNString(false, Some(src.uid.clone())));
                    }
                },
            );
        }
        prnn_button_dict.hide();
        let last_prnn_path = Rc::new(RefCell::new(None::<String>));
        let state_cb = Rc::clone(&last_prnn_path);
        
        prnn_button_dict_wrapper.handle({
            let s = app_sender;
            let prnn_button_dict = prnn_button_dict.clone();
            move |b, event| match event {
                enums::Event::Released => {
                    if fltk::app::event_mouse_button() == fltk::app::MouseButton::Left {
                        if GLOBAL_SETTINGS.prnn_button_dropdown {
                            let current_data = state_cb.borrow();
                            //dbg!(&*current_data);
                            if let Some(path) = &*current_data {
                                s.send(AppEvent::PlayAudio(path.to_string(), true));
                            } else if let Some(item) = prnn_button_dict.menu()
                            && let Some(mut selected) = item.popup(b.x(), b.y() + b.h()) {
                                selected.do_callback(&prnn_button_dict); 
                            }
                        } else {
                            s.send(AppEvent::PRNNString(false, None));
                        }
                        true
                    } else if fltk::app::event_mouse_button() == fltk::app::MouseButton::Right {
                        if let Some(item) = prnn_button_dict.menu()
                        && let Some(mut selected) = item.popup(b.x(), b.y() + b.h()) {
                            selected.do_callback(&prnn_button_dict); 
                        }
                        true
                    } else {
                        false
                    }
                }
                _ => false,
            }
        });
        

        window.hotspot(&close_button_dict);
		window.show();
		window.set_opacity(GLOBAL_SETTINGS.popup_opacity); //0.8
		window.hide();



		let is_inner_dict = Rc::new(RefCell::new(false));
		frame_dict.handle({
            let mut win_popup_dict = window.clone();
            let is_inner_dict = Rc::clone(&is_inner_dict);
            move |_t, event| {
                borderless_win_frame_handler(event, &mut win_popup_dict, &is_inner_dict)
            }
        });
		window.handle({
            //popup borderless window resizing and dragging
            let mut coords = BLWCoords::default();
            let is_inner_dict = Rc::clone(&is_inner_dict);

            move |window, event| {
                borderless_win_handler(window, event, &mut coords, &is_inner_dict)
            }
        });
		close_button_dict.set_callback({
            let mut win_popup_dict = window.clone();
            move |_| {
                win_popup_dict.hide();
            }
        });

		fav_button_dict.set_callback({
            let s = app_sender;
            move |_| {
                s.send(AppEvent::ToggleFav(true));
            }
        });

        refresh_button_dict.set_callback({
            let s = app_sender;
            move |_button| {
                s.send(AppEvent::RequestDictEntry(None, false, true, false));
            }
        });
		open_button_dict.set_callback({
            //let s = app_sender;
            let mut main_win = main_win.clone();
            let mut win_popup_dict = window.clone();
            move |_| {
                main_win.show();
                let _ = main_win.take_focus();
                win_popup_dict.hide();
            }
        });
		window.clone().set_callback(|w| {
            // We intercept the closing of the window here
            w.hide();
        });

		window.resize(100, 100, UICONFIG.popup_dict_w, UICONFIG.popup_dict_h);

		DictPopupView {
			txt_popup_dict: txt_dict,
            txt_src_popup_dict: txt_src,
			title_frame_dict,
			src_dict: "".to_string(),
			prnn_index: 0,
			window,
			dict_buttons,
			fav_button_dict,
            last_prnn_path,
            history_btns
		}
    }

    pub fn set_last_prnn_path(&self, data: Option<String>) {
        *self.last_prnn_path.borrow_mut() = data;
    }
}
