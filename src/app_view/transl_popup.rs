//use debug_print::{debug_println as dprintln};
use fltk::{
    prelude::*,
    window,
    window::DoubleWindow,
    text,
    enums,
    button,
    group,
    //image::SvgImage,
    //image::PngImage,
    image::IcoImage,
    frame::Frame,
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
use crate::utils::widgets::TooltipExt;
use crate::utils::widgets::IconExt;

use super::GLOBAL_SETTINGS;
use super::UICONFIG;
use super::t;


pub struct TranslPopupView {
    pub translator_buttons: HashMap<String, fltk::button::RadioButton>,
    pub fav_button: button::Button,
    pub split_view_button: button::Button,
    pub txt_popup: text::TextDisplay,
    pub txt_src_popup: text::TextEditor,
    pub flex_textarea: group::Flex,
    pub flex_divider: group::Flex,
    pub flex_divider_buttons: group::Flex,
    pub translate_button: button::Button,
    pub title_frame: Frame,
    pub src: String, //todo: use app_state.src_text
    pub window: DoubleWindow,
    pub stop_button: button::Button,
    pub last_tts_path: Rc<RefCell<Option<String>>>,
    pub history_btns: Option<(button::Button, button::Button)>,
}

impl TranslPopupView {
    pub fn new(app_sender: fltk::app::Sender<AppEvent>, main_win: DoubleWindow, win_popup_dict: DoubleWindow, tooltip_win: fltk::window::OverlayWindow, tooltip_text: fltk::frame::Frame) -> Self {

        let working_dir = std::env::current_dir().unwrap();
        let text_bg_color_popup = enums::Color::from_hex_str(&GLOBAL_SETTINGS.text_bg_color_popup).unwrap_or(enums::Color::from_hex(0xF0F0F0));

    	////////////////////---------------BEGIN POPUP WIN---------------/////////////////////
        let mut window = window::Window::default().with_size(ui_scale(550), ui_scale(200));
        let mut frame_wrapper = group::Flex::default().column().size_of_parent();
        frame_wrapper.set_margins(ui_scale(3),ui_scale(3),ui_scale(3),ui_scale(3));
        let mut frame = group::Flex::default().column();
        frame.set_spacing(ui_scale(3));
        frame.set_frame(fltk::enums::FrameType::EngravedBox);

        ////////////////////---------------TITLEBAR---------------/////////////////////
        let mut flex_titlebar = group::Flex::default().row();
        flex_titlebar.set_margins(ui_scale(2),ui_scale(2),ui_scale(3),0);
        flex_titlebar.set_pad(ui_scale(5));

        let mut close_button = button::Button::new(ui_scale(5), ui_scale(5), ui_scale(18), ui_scale(18), "");
        close_button.set_png_icon("close");
        //close_button.set_tooltip(t!(close));
        close_button.with_overlay_tooltip(&tooltip_win, &tooltip_text, t!(close));
        
        //if GLOBAL_SETTINGS.show_replace_btn {
            //let _space_btn_0 = Frame::default();
            //flex_titlebar.fixed(&_space_btn_0, ui_scale(1));
        //}
        if GLOBAL_SETTINGS.show_copy_btn {
            let mut copy_button = button::Button::new(ui_scale(5), ui_scale(5), ui_scale(18), ui_scale(18), "");
            copy_button.set_png_icon("copy");
            copy_button.with_overlay_tooltip(&tooltip_win, &tooltip_text, t!(copy));
            flex_titlebar.fixed(&copy_button, ui_scale(18));
            copy_button.set_callback({
                let s = app_sender;
                let mut win_popup = window.clone();
                move |_| {
                    s.send(AppEvent::Copy(false));
                    //s.send(AppEvent::CopyAndReplace(false));
                    if GLOBAL_SETTINGS.hide_after_copy {
                        win_popup.hide();
                    }
                }
            });
        }
        
        if GLOBAL_SETTINGS.show_replace_btn {
            let mut replace_button = button::Button::new(ui_scale(5), ui_scale(5), ui_scale(18), ui_scale(18), "");
            replace_button.set_png_icon("replace");
            replace_button.with_overlay_tooltip(&tooltip_win, &tooltip_text, t!(replace));
            flex_titlebar.fixed(&replace_button, ui_scale(18));
            replace_button.set_callback({
                //let s = app_sender;
                let mut win_popup = window.clone();
                move |_| {
                    //s.send(AppEvent::Replace(false));
                    if GLOBAL_SETTINGS.hide_after_copy {
                        win_popup.hide();
                    }
                }
            });
        }

        let history_btns = if GLOBAL_SETTINGS.show_history_btns {
            let _space_btn_0 = Frame::default();
            flex_titlebar.fixed(&_space_btn_0, ui_scale(1));
            
            let mut prev_button = button::Button::new(ui_scale(5), ui_scale(5), ui_scale(18), ui_scale(18), "");
            prev_button.set_png_icon("prev");
            //prev_button.with_overlay_tooltip(&tooltip_win, &tooltip_text, t!(replace));
            flex_titlebar.fixed(&prev_button, ui_scale(18));
            prev_button.set_callback({
                let s = app_sender;
                move |_| {
                    s.send(AppEvent::Previous(false));
                }
            });
            let mut next_button = button::Button::new(ui_scale(5), ui_scale(5), ui_scale(18), ui_scale(18), "");
            next_button.set_png_icon("next");
            //next_button.with_overlay_tooltip(&tooltip_win, &tooltip_text, t!(replace));
            flex_titlebar.fixed(&next_button, ui_scale(18));
            next_button.set_callback({
                let s = app_sender;
                move |_| {
                    s.send(AppEvent::Next(false));
                }
            });
            next_button.deactivate();
            Some((prev_button, next_button))
        } else {
            None
        };
        

        let mut stop_button = button::Button::new(ui_scale(5), ui_scale(5), ui_scale(18), ui_scale(18), "");
        stop_button.set_png_icon("stop");
        stop_button.with_overlay_tooltip(&tooltip_win, &tooltip_text, t!(close));

        
        let mut title_frame = Frame::default().with_label("").with_align(fltk::enums::Align::Right);
        title_frame.set_label_size(GLOBAL_SETTINGS.ui_font_size);
        let _status_s_frame = Frame::default();

        let mut fav_button = button::Button::new(ui_scale(51), ui_scale(5), ui_scale(18), ui_scale(18), "");
        fav_button.set_png_icon("fav");
        //fav_button.set_tooltip(t!(add_to_fav));
        fav_button.with_overlay_tooltip(&tooltip_win, &tooltip_text, t!(add_to_fav));

        let mut refresh_button = button::Button::new(ui_scale(51), ui_scale(5), ui_scale(18), ui_scale(18), "");
        refresh_button.set_png_icon("refresh");
        //refresh_button.set_tooltip(t!(refresh));
        refresh_button.with_overlay_tooltip(&tooltip_win, &tooltip_text, t!(refresh));

        let mut lng_menu_button_wrapper = button::Button::new(ui_scale(51), ui_scale(5), ui_scale(18), ui_scale(18), "");
        lng_menu_button_wrapper.set_png_icon("settings");
        //lng_menu_button_wrapper.set_tooltip(t!(lang));
        //lng_menu_button_wrapper.with_overlay_tooltip(&tooltip_win, &tooltip_text, t!(lang));
        let mut lng_menu_button = fltk::menu::MenuButton::default();//.with_type(fltk::menu::MenuButtonType::Popup3);

        let mut tts_menu_button_wrapper = button::Button::new(ui_scale(28), ui_scale(5), ui_scale(18), ui_scale(18), "");
        tts_menu_button_wrapper.set_png_icon("audio");
        let mut tts_button = fltk::menu::MenuButton::default();
        //tts_button.set_png_icon("audio");
        //tts_button.set_tooltip(t!(tts));
        //tts_button.with_overlay_tooltip(&tooltip_win, &tooltip_text, t!(tts));
        
        /*let mut qsettings_button = button::Button::new(51, 5, 18, 18, "");
        if let Ok(image) = PngImage::load(working_dir.join(r"icons\settings.png").to_str().unwrap_or("")) {
            qsettings_button.set_image(Some(image));
            qsettings_button.set_align(fltk::enums::Align::Center | fltk::enums::Align::ImageBackdrop);
        }*/
        
        let mut dict_button = button::Button::new(ui_scale(51), ui_scale(5), ui_scale(18), ui_scale(18), "");
        dict_button.set_png_icon("dict");
        //dict_button.set_tooltip(t!(send_to_dict));
        dict_button.with_overlay_tooltip(&tooltip_win, &tooltip_text, t!(send_to_dict));

        let _space_btn = Frame::default();
        let mut split_view_button = button::Button::new(ui_scale(51), ui_scale(5), ui_scale(18), ui_scale(18), "");
        split_view_button.set_png_icon("split_v");

        let mut open_button = button::Button::new(ui_scale(51), ui_scale(5), ui_scale(18), ui_scale(18), "");
        open_button.set_png_icon("open");
        //open_button.set_tooltip(t!(open_main_win));
        open_button.with_overlay_tooltip(&tooltip_win, &tooltip_text, t!(open_main_win));

        flex_titlebar.fixed(&close_button, ui_scale(18));
        flex_titlebar.fixed(&stop_button, ui_scale(18));
        flex_titlebar.fixed(&title_frame, ui_scale(1));
        flex_titlebar.fixed(&_space_btn, ui_scale(2));
        flex_titlebar.fixed(&split_view_button, ui_scale(18));
        flex_titlebar.fixed(&fav_button, ui_scale(18));
        flex_titlebar.fixed(&refresh_button, ui_scale(18));
        flex_titlebar.fixed(&lng_menu_button_wrapper, ui_scale(18));
        flex_titlebar.fixed(&tts_menu_button_wrapper, ui_scale(18));
        flex_titlebar.fixed(&dict_button, ui_scale(18));
        //flex_titlebar.fixed(&qsettings_button, 18);
        flex_titlebar.fixed(&open_button, ui_scale(18));

        frame.fixed(&flex_titlebar, ui_scale(20));
        flex_titlebar.end();
        ////////////////////---------------END TITLEBAR---------------/////////////////////

        ////////////////////---------------FLEXBOX1---------------/////////////////////
        let mut flex = group::Flex::default().column();
        flex.set_margins(0, 0, 0, 0);
        flex.set_spacing(ui_scale(7));

        let mut flex_textarea = group::Flex::default().row();
        /////TEXTAREA
        //let mut txt_src_popup_wrapper = group::Flex::default().column();
        let mut txt_src = text::TextEditor::default();
        txt_src.set_text_size(GLOBAL_SETTINGS.text_font_size);
        //txt_src.set_color(text_bg_color_popup);
        txt_src.set_frame(fltk::enums::FrameType::FlatBox);
        txt_src.wrap_mode(text::WrapMode::AtBounds, 0);

        let mut flex_divider = group::Flex::default().column();
        let mut flex_divider_buttons = group::Flex::default().column();
        flex_divider_buttons.set_margins(0, 0, 0, 0);
        flex_divider_buttons.set_spacing(ui_scale(7));
        //flex_textarea.set_align(fltk::enums::Align::Center | fltk::enums::Align::Inside);

        let _space_l = Frame::default();
        let mut translate_button = button::Button::new(ui_scale(0), ui_scale(0), ui_scale(18), ui_scale(18), "");
        //.with_label(t!(translate));
        translate_button.set_callback({
                let s = app_sender;
                move |_b| {
                    s.send(AppEvent::TranslateExistingText(false, false, true));
                }
        });
        translate_button.set_png_icon("translate");
        let _space_r = Frame::default();
        flex_divider_buttons.fixed(&translate_button, ui_scale(25));
        flex_divider_buttons.end();
        flex_divider.fixed(&flex_divider_buttons, ui_scale(25));
        flex_divider.end();
        flex_textarea.fixed(&flex_divider, ui_scale(29));
        //txt_src_popup_wrapper.end();

        let mut txt = text::TextDisplay::default();
        txt.set_text_size(GLOBAL_SETTINGS.text_font_size);
        txt.set_color(text_bg_color_popup);
        txt.set_frame(fltk::enums::FrameType::FlatBox);
        //txt.set_buffer(translation_buf.clone());
        txt.wrap_mode(text::WrapMode::AtBounds, 0);
        flex_textarea.end();
        
        /////-----BEGIN FLEX INNER (TRANSLATION BUTTONS)-----/////
        let mut flex2 = group::Flex::default().column();
        flex2.set_spacing(5);

        let mut flex_buttons_wrapper = group::Flex::default().column();
        flex_buttons_wrapper.set_margins(ui_scale(15), 0, ui_scale(15), 0);
        let flex_buttons = group::Flex::default().row();

        let mut translator_buttons: HashMap<String, fltk::button::RadioButton> = HashMap::new();
        let btn_n = GLOBAL_SETTINGS.translators.iter().filter(|s| s.enabled).count();
        for qwe in GLOBAL_SETTINGS.translators.iter() {
            if !qwe.enabled {
                continue;
            }
            let mut button = button::RadioButton::new(0, 0, ui_scale(180), ui_scale(25), &*qwe.name);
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
            if qwe.uid == UICONFIG.selected_translator {
                button.set(true);
            }
            button.set_callback({
                let s = app_sender;
                move |_b| {
                    s.send(AppEvent::SetTranslator(qwe.uid.clone()));
                    s.send(AppEvent::TranslateExistingText(false, false, false));
                }
            });
            translator_buttons.insert(qwe.uid.clone(), button);
        }

        flex_buttons.end();
        flex2.fixed(&flex_buttons_wrapper, ui_scale(25));
        flex_buttons_wrapper.end();
        
        flex.fixed(&flex2, ui_scale(31));
        
        flex2.end();
        /////-----END FLEX INNER (TRANSLATION BUTTONS)-----/////
        //flex2.auto_layout();
        
        flex.end();
        ////////////////////---------------END FLEXBOX1---------------/////////////////////
        
        frame.end();
        frame_wrapper.end();
        window.make_resizable(true);
        window.set_border(false);
        window.set_frame(fltk::enums::FrameType::UpBox);
        window.resizable(&window);
        window.size_range(ui_scale(400), ui_scale(150), 0 ,0);
        window.end();        
        ////////////////////---------------END POPUP WIN---------------/////////////////////



        lng_menu_button.add(
                "From:",
                fltk::enums::Shortcut::None,
                fltk::menu::MenuFlag::Inactive,
                |_| {}
        );
        
        for item in &GLOBAL_SETTINGS.pinned_src_languages {
            let lng = Lang::from_str(item).unwrap_or(Lang::En);
            let name_from = format!("&{}", lng.name());
            lng_menu_button.add(
                name_from.as_ref(),
                fltk::enums::Shortcut::None,
                fltk::menu::MenuFlag::Normal,
                {
                    let s = app_sender;
                    let lng = lng.clone();
                    move |_b| {
                        s.send(AppEvent::SetSrcLang(lng.clone()));
                        s.send(AppEvent::TranslateExistingText(false, false, false));
                    }
                },
            );
        }
        
        for lng in Lang::iter() {
            let name_from = format!("All (source)/{}", lng.name());
            lng_menu_button.add(
                name_from.as_ref(),
                fltk::enums::Shortcut::None,
                fltk::menu::MenuFlag::Normal,
                {
                    let s = app_sender;
                    let lng = lng.clone();
                    move |_b| {
                        s.send(AppEvent::SetSrcLang(lng.clone()));
                        s.send(AppEvent::TranslateExistingText(false, false, false));
                    }
                },
            );
        };
        //lng_menu_button.add("", fltk::enums::Shortcut::None, fltk::menu::MenuFlag::MenuDivider, |_| {});
        lng_menu_button.add(
                "To:",
                fltk::enums::Shortcut::None,
                fltk::menu::MenuFlag::Inactive,
                |_| {}
        );
        

        for item in &GLOBAL_SETTINGS.pinned_target_languages {
            let lng = Lang::from_str(item).unwrap_or(Lang::Ru);
            let name_to = format!("&{} ", lng.name());
            lng_menu_button.add(
                name_to.as_ref(),
                fltk::enums::Shortcut::None,
                fltk::menu::MenuFlag::Normal,
                {
                    let s = app_sender;
                    let lng = lng.clone();
                    move |_b| {
                        s.send(AppEvent::SetTargetLang(lng.clone()));
                        s.send(AppEvent::TranslateExistingText(false, false, false));
                    }
                },
            );
        }
        for lng in Lang::iter() {
            let name_to = format!("All (target)/{}", lng.name());
            lng_menu_button.add(
                name_to.as_ref(),
                fltk::enums::Shortcut::None,
                fltk::menu::MenuFlag::Normal,
                {
                    let s = app_sender;
                    let lng = lng.clone();
                    move |_b| {
                        s.send(AppEvent::SetTargetLang(lng.clone()));
                        s.send(AppEvent::TranslateExistingText(false, false, false));
                    }
                },
            );
        };

        lng_menu_button.hide();
        
        lng_menu_button_wrapper.set_callback(move |b| {
            if let Some(item) = lng_menu_button.menu()
                && let Some(mut selected) = item.popup(b.x(), b.y() + b.h()) {
                    selected.do_callback(&lng_menu_button); 
            }
        });



        for srvc in GLOBAL_SETTINGS.tts_services.iter() {
            if !srvc.enabled {
                continue;
            }
            for tts_voice in srvc.voices.iter() {
                let name = format!("{}-{}", &*srvc.name, tts_voice);
                tts_button.add(
                    &name,
                    fltk::enums::Shortcut::None,
                    fltk::menu::MenuFlag::Normal,
                    {
                        let s = app_sender;
                        move |_b| {
                            s.send(AppEvent::SetTTSEngine(srvc.uid.clone(), tts_voice.clone()));
                            s.send(AppEvent::TTSRun(None, Some(srvc.uid.clone()), Some(tts_voice.clone())));
                        }
                    },
                );
            }
        }
        tts_button.hide();
        let last_tts_path = Rc::new(RefCell::new(None::<String>));
        let state_cb = Rc::clone(&last_tts_path);
        
        tts_menu_button_wrapper.handle({
            let s = app_sender;
            let tts_button = tts_button.clone();
            move |b, event| match event {
                enums::Event::Released => {
                    if fltk::app::event_mouse_button() == fltk::app::MouseButton::Left {
                        if GLOBAL_SETTINGS.tts_button_dropdown {
                            let current_data = state_cb.borrow();
                            //dbg!(&*current_data);
                            if let Some(path) = &*current_data {
                                s.send(AppEvent::PlayAudio(path.to_string(), false));
                            } else if let Some(item) = tts_button.menu()
                            && let Some(mut selected) = item.popup(b.x(), b.y() + b.h()) {
                                selected.do_callback(&tts_button); 
                            }
                        } else {
                            s.send(AppEvent::TTSRun(None, None, None));
                        }
                        true
                    } else if fltk::app::event_mouse_button() == fltk::app::MouseButton::Right {
                        if let Some(item) = tts_button.menu()
                        && let Some(mut selected) = item.popup(b.x(), b.y() + b.h()) {
                            selected.do_callback(&tts_button); 
                        }
                        true
                    } else {
                        false
                    }
                }
                _ => false,
            }
        });
        

        window.hotspot(&close_button);
        //hide popup window at startup
        window.show();
        window.set_opacity(GLOBAL_SETTINGS.popup_opacity); //This should be called on a shown window
        window.hide();

        //IMPL RESIZING/DRAGGING BHVR FOR BORDELESS WINDOW
        let is_inner = Rc::new(RefCell::new(false));
        frame.handle({
            let mut win_popup = window.clone();
            let is_inner = Rc::clone(&is_inner);
            move |_t, event| {
                borderless_win_frame_handler(event, &mut win_popup, &is_inner)
            }
        });
        window.handle({
            //popup borderless window resizing and dragging
            let mut coords = BLWCoords::default();
            let is_inner = Rc::clone(&is_inner);

            move |window, event| {
                borderless_win_handler(window, event, &mut coords, &is_inner)
            }
        });

        //WIDGET CALLBACKS
        close_button.set_callback({
            let mut win_popup = window.clone();
            move |_| {
                win_popup.hide();
            }
        });
        stop_button.set_callback({
            let s = app_sender;
            move |_| {
                s.send(AppEvent::TerminateAll);
            }
        });
        split_view_button.set_callback({
            let s = app_sender;
            move |_| {
                s.send(AppEvent::ToggleSplitView(false));
            }
        });
        fav_button.set_callback({
            let s = app_sender;
            move |_| {
                s.send(AppEvent::ToggleFav(false));
            }
        });
        dict_button.set_callback({
            let win_popup = window.clone();
            let mut win_popup_dict = win_popup_dict.clone();
            let s = app_sender;
            move |_button| {
                win_popup_dict.show();
                win_popup_dict.set_pos(win_popup.x_root() + ui_scale(50), win_popup.y_root() + ui_scale(50));
                win_popup_dict.set_on_top();
                
                s.send(AppEvent::SendToDict());
            }
        });

        refresh_button.set_callback({
            let s = app_sender;
            move |_button| {
                s.send(AppEvent::TranslateExistingText(false, true, false));
            }
        });
        
        /*refresh_button_main.set_callback({
            let s = app_sender;
            move |_button| {
                s.send(AppEvent::Translate(true, true, false));
                s.send(AppEvent::RequestDictEntry(true, true, false));
            }
        });*/
        open_button.set_callback({
            //let s = app_sender;
            let mut main_win = main_win.clone();
            let mut win_popup = window.clone();
            move |_| {
                main_win.show();
                let _ = main_win.take_focus();
                win_popup.hide();
            }
        });
        
        
        window.clone().set_callback(|w| {
            // We intercept the closing of the window here
            w.hide();
        });

        window.resize(100, 100, UICONFIG.popup_w, UICONFIG.popup_h);

        stop_button.hide();

		TranslPopupView {
			txt_popup: txt,
            txt_src_popup: txt_src,
            flex_divider,
            flex_divider_buttons,
            translate_button,
            flex_textarea,
			title_frame,
            window,
            translator_buttons,
            fav_button,
            split_view_button,
            stop_button,
            src: "".to_string(),
            last_tts_path,
            history_btns
		}
    }

    pub fn set_last_tts_path(&self, data: Option<String>) {
        *self.last_tts_path.borrow_mut() = data;
    }
}
