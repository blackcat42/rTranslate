#![allow(clippy::too_many_arguments)]

use debug_print::{debug_println as dprintln};
use serde_json::Value;
use crate::types::{AppEvent, Translator, Lang, UIState, TranslResult};
use crate::settings::TranslatorOption;
use std::sync::{Arc};
use std::sync::atomic::{AtomicBool, Ordering};
use std::{thread, time::Duration};
use anyhow::{anyhow, Result};
use super::GLOBAL_SETTINGS;
use path_slash::PathBufExt as _;

use std::str::FromStr;
use crate::utils::rt_request;

pub struct GT2 {
    is_running: Arc<AtomicBool>,
    app_sender: fltk::app::Sender<AppEvent>,
    options: TranslatorOption
}

impl GT2 {
    pub fn new(app_sender: fltk::app::Sender<AppEvent>, options: TranslatorOption) -> Result<Self> {
        let is_running = Arc::new(AtomicBool::new(false));
        //let uid = "tr_google2".to_string();
        Ok(Self {is_running, app_sender, options})
    }
}
impl Translator for GT2 {
    fn terminate(&mut self) {
        
    }
    fn is_processing(&self) -> bool {
        false
    }
    fn get_uid(&self) -> &str {
        &self.options.uid
    }
    fn get_name(&self) -> &str {
        &self.options.name
    }
    fn get_opts(&self) -> TranslatorOption {
        self.options.clone()
    }
    
    fn translate(&mut self, src_id: i64, text: String, src_lang: Lang, target_lang: Lang) {

        if !self.is_running.load(Ordering::SeqCst) {
            thread::spawn({
                let app_sender = self.app_sender;
                let is_running = Arc::clone(&self.is_running);
                let name = self.get_name().to_string();
                let uid = self.get_uid().to_string();
                let use_proxy = self.options.use_proxy;
                let emulation = self.options.emulation.clone();
                let cookies = self.options.cookies;
                move || {
                    is_running.store(true, Ordering::SeqCst);
                                        
                    let transl_result = send_tr_request(&uid, text.clone(), src_lang.clone(), target_lang.clone(), use_proxy, emulation, cookies);
                    match transl_result {
                        Ok(t_text) => {
                            //dprintln!("lng: {}", t_text.1.unwrap_or("".to_string())); //TODO!
                             app_sender.send(AppEvent::SaveTranslation(TranslResult {
                                src_id, 
                                text: text.clone(), 
                                tr_uid: uid.clone(), 
                                src: t_text.1.clone(), 
                                target: target_lang.clone(), 
                                translation_text: t_text.0.clone()
                            }));
                            app_sender.send(AppEvent::UpdateUi(UIState {
                                src_text: text,
                                tr_uid: Some(uid), 
                                translator: Some(name), 
                                src: Some(t_text.1), 
                                target: Some(target_lang), 
                                translation_text: Some(t_text.0),
                                is_fav: None
                            }, false));
                        }
                        Err(e) => {
                            app_sender.send(AppEvent::SetReady(Some(e.to_string()), false));
                            //app_sender.send(AppEvent::SetStatus(e.to_string().as_str().into(), true, false));
                        }
                    }
                    thread::sleep(Duration::from_millis((GLOBAL_SETTINGS.http_throttling * 1000.0) as u64));
                    is_running.store(false, Ordering::SeqCst);
                }
            });
        } else {
            self.app_sender.send(AppEvent::SetReady(Some("error: rate limit".to_string()), false));
            //self.app_sender.send(AppEvent::SetStatus("error: rate limit".into(), true, false));
        }
    }
}


fn send_tr_request(srvc_uid: &str, selected_text: String, src_lang: Lang, target_lang: Lang, proxy: bool, emulation: String, cookies: bool) -> Result<(String, Lang)> {
    let mut response = "".to_string();

    let src_lang_ref = if src_lang != Lang::Auto {
        src_lang.as_ref()
    } else {
        "auto"
    };



    //TODO: /v1/translateHtml does not preserve line breaks (and if we put an array of strings, they will not share context)
    //TODO: (upd) <pre> or <br> also break the context?

    //let selected_text: String = selected_text.lines().map(|s| serde_json::to_string(s).unwrap_or("\"\"".to_string())).filter(|item| *item != "\"\"".to_string()).collect::<Vec<String>>().join(","); //array of strings (serialized)
    let selected_text = format!("<pre>{}</pre>", selected_text);
    let selected_text = serde_json::to_string(&selected_text)?;
    let src_lang_ref = serde_json::to_string(src_lang_ref)?;
    let target_lang = serde_json::to_string(target_lang.as_ref())?;

    let req_body = format!("[[[{}],{},{}],\"wt_lib\"]", selected_text, src_lang_ref, target_lang);
    dprintln!("{}", req_body);
    let mut headers = std::collections::HashMap::new();
    headers.insert("Host".into(), "translate-pa.googleapis.com".into());
    headers.insert("User-Agent".into(), "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/137.0.0.0 Safari/537.36".into());
    let api_key = GLOBAL_SETTINGS.google_translate_api_key.clone();
    let result = if !api_key.is_empty() {
        headers.insert("X-Goog-API-Key".into(), api_key.clone());
        headers.insert("Content-Type".into(), "application/json+protobuf".into());

        let mut client = rt_request::Client::builder()
            //.emulation("Chrome137")
            .default_headers(headers)
            .timeout(Duration::from_secs(GLOBAL_SETTINGS.http_request_timeout))
            .proxy(proxy);
        if !emulation.is_empty() {
            client = client.emulation(emulation);
        }
        if cookies {
            let cookie_path = format!(
                "cookies/{}_{}.txt", 
                srvc_uid, 
                twox_hash::XxHash32::oneshot(42, "https://translate-pa.googleapis.com".as_bytes())
            );
            client = client.netscape_cookies_send(std::path::PathBuf::from_slash(&cookie_path));
            client = client.netscape_cookies_write(std::path::PathBuf::from_slash(&cookie_path));
        }
        let client = client.build()?;

        let resp = client.post("https://translate-pa.googleapis.com/v1/translateHtml").version("HTTP_11").body(req_body).send()?.text()?;

        dprintln!("{}", resp);
        Ok(resp)
    } else {
        Err(anyhow!("No api key found. Please check settings.json : \"google_translate_api_key\""))
    };

    match result {
        Ok(json_data) => {
            let value: Value = serde_json::from_str(json_data.as_str())?;
            let mut src_lng_suggested = src_lang.clone();
            if let Some(items) = value.as_array() {
                if items.get(0).is_some() && let Some(tr_items) = items[0].as_array() {
                    for item_value in tr_items {
                        if let Some(text) = item_value.as_str() {
                            response.push_str(text);
                            response.push('\n');
                        }
                    };

                    if let Some(arr1) = items.get(1) && let Some(lang) = arr1.get(0) {
                        src_lng_suggested = Lang::from_str(lang.as_str().unwrap_or("auto")).unwrap_or(src_lang);
                    }
                } else if items.get(0).is_some() && items.get(1).is_some() 
                && let Some(error) = items[0].as_i64() 
                && error == 3 {
                    if let Some(error_txt) = items[1].as_str() {
                        return Err(anyhow!(error_txt.to_string()));
                    } else {
                        return Err(anyhow!("error"));
                    }
                }
            } 

            if response.chars().count() > 1 {
                response = html_escape::decode_html_entities(&response).to_string();
                let response_s = response.trim();
                let response_s = response_s.strip_prefix("<pre>").unwrap_or(response_s);
                let response_s = response_s.strip_suffix("</pre>").unwrap_or(response_s).to_string();
                Ok((response_s, src_lng_suggested))
            } else {
                Err(anyhow!("error"))
            }
        }
        Err(err) => {
            Err(err)
        }
    }
}
