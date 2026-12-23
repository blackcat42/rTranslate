use debug_print::{debug_println as dprintln};
use fltk::{
    app,
};

//TODO: rewrite, split into separate modules and traits, remove is_dict flags, etc...

use rusqlite::{params, Connection, ToSql};
const SEED: u32 = 42;

use std::collections::HashMap;
use std::convert::AsRef;
use std::str::FromStr;

use fancy_regex::Regex;
use twox_hash::XxHash32;
use anyhow::{anyhow, Result};
use unicode_truncate::UnicodeTruncateStr;

use crate::types::{
    AppEvent, 
    Lang, 
    Translator, 
    Dictionary, 
    TTService, 
    PRNNService, 
    UIState, 
    UIStateDict, 
    TTSource,
    PRNNSource,
    TranslSource,
    TranslResult,
    DictResult
};
use crate::settings::ServiceType;


use super::tr_services::sidecar_translator;
use super::tr_services::qt_translator;
use super::tr_services::openai_translator;
use super::tr_services::google_translate;
use super::tr_services::google_translate2;
use super::tr_services::deepl_translate;


use super::dict_services::wiktionary_en;
use super::dict_services::google_dict;
use super::dict_services::user_dict;
use super::dict_services::qt_dict;


use super::prnn_services::prnn_wiki;
use super::prnn_services::prnn_google;


use super::tts_services::nodejs_tts;
use super::tts_services::openai_tts;
use super::tts_services::fish_tts;
use super::tts_services::google_tts;

use super::GLOBAL_SETTINGS;

use crate::utils::helpers::app_message;
use crate::utils::helpers::RE_UID;

pub struct AppState {
    pub app_sender: fltk::app::Sender<AppEvent>,

    pub src_id: i64, //todo u32
    pub src_id_dict: i64,
    pub src_text: String,
    pub src_text_dict: String,

    pub selected_translator: String,
    pub selected_dict: String,
    pub selected_tts_voice: String,
    pub selected_tts_service: String,
    pub selected_prnn_source: String,

    pub selected_src: Lang,
    pub selected_target: Lang,

    pub translators: HashMap<String, Box<dyn Translator>>,
    pub dictionaries: HashMap<String, Box<dyn Dictionary>>,
    pub tts_services: HashMap<String, Box<dyn TTService>>,
    pub prnn_services: HashMap<String, Box<dyn PRNNService>>,

    pub db: Option<Connection>,
    src_preprocessing_regex: Option<Regex>,
}

impl AppState {
    pub fn new(app_sender: fltk::app::Sender<AppEvent>, conn: Option<Connection>) -> Self {
        let re_str_find = &GLOBAL_SETTINGS.re_str_find;
        let src_preprocessing_regex = if !re_str_find.is_empty() {
                let re = Regex::new(re_str_find);
                let re = re.unwrap_or_else(|e| {
                    let error_str = format!("settings.json re_str_find error: {}", e);
                    app_message(&error_str);
                    panic!("settings.json error");
                });
                Some(re)
            } else {
                None
            };

        Self {
            app_sender,
            src_id: 0,
            src_id_dict: 0,
            src_text: "".to_string(),
            src_text_dict: "".to_string(),
            selected_translator: "".to_string(),
            selected_dict: "".to_string(),
            selected_tts_voice: "".to_string(),
            selected_tts_service: "".to_string(),
            selected_prnn_source: "".to_string(),
            selected_src: Lang::from_str(GLOBAL_SETTINGS.pinned_src_languages.first().unwrap_or(&"en".to_string())).unwrap_or(Lang::En),
            selected_target: Lang::from_str(GLOBAL_SETTINGS.pinned_target_languages.first().unwrap_or(&"ru".to_string())).unwrap_or(Lang::Ru),

            db: conn,
            src_preprocessing_regex,

            translators: HashMap::new(),
            dictionaries: HashMap::new(),
            tts_services: HashMap::new(),
            prnn_services: HashMap::new(),
        }
    }

    pub fn is_processing(&mut self) -> bool {
        let mut is_proc = false;
        for t in self.translators.iter_mut() {
            if t.1.is_processing() {
                is_proc = true;
            }
        }
        for tts in self.tts_services.iter_mut() {
            if tts.1.is_processing() {
                is_proc = true;
            }
        }
        is_proc
    }

    pub fn init_services(&mut self) {
        self.translators.clear();
        self.dictionaries.clear();
        self.tts_services.clear();
        self.prnn_services.clear();

        let working_dir = std::env::current_dir().unwrap_or_else(|e| {
            app_message("current_dir");
            panic!("Error: {}", e);
        });
    
        for value in GLOBAL_SETTINGS.translators.iter() {
            if !RE_UID.is_match(&value.uid) {
                app_message(&format!("settings.json: Failed to parse uid({})", value.uid));
                continue;
            }
            if !value.enabled {
                continue;
            }
            let t: Result<Box<dyn Translator>> = match value.service_type {
                ServiceType::Native => {
                    if value.uid == "tr_google" {
                        google_translate::GT::new(self.app_sender, value.clone())
                        .map(|t| Box::new(t) as Box<dyn Translator>)
                    } else if value.uid == "tr_google2" {
                        google_translate2::GT2::new(self.app_sender, value.clone())
                        .map(|t| Box::new(t) as Box<dyn Translator>)
                    } else if value.uid == "tr_deepl" {
                        deepl_translate::DL::new(self.app_sender, value.clone())
                        .map(|t| Box::new(t) as Box<dyn Translator>)
                    } else {
                        Err(anyhow!("err"))
                    }
                },
                ServiceType::Sidecar => {
                    if value.service_type == ServiceType::Sidecar
                    && !value.command.is_empty() {
                        sidecar_translator::ST::new(self.app_sender, value.clone())
                        .map(|t| Box::new(t) as Box<dyn Translator>)
                    } else {
                        Err(anyhow!("err"))
                    }
                },
                ServiceType::OpenAI => {
                    if !value.openai_url.is_empty() && !value.openai_model.is_empty() {
                        openai_translator::OA::new(self.app_sender, working_dir.clone(), value.clone())
                        .map(|t| Box::new(t) as Box<dyn Translator>)
                    } else {
                        Err(anyhow!("err"))
                    }
                },
                ServiceType::QTranslate => {
                    qt_translator::QT::new(self.app_sender, value.clone()).map(|t| Box::new(t) as Box<dyn Translator>)
                },
                ServiceType::DSLDict => Err(anyhow!("err")),
            };
            match t {
                Ok(t) => {
                    self.translators.insert(value.uid.clone(), t);
                }
                Err(e) => {
                    app_message(&format!("{}", e));
                }
            }
        }
        //app_state.translators.entry(String::from("tr_google")).or_insert_with(|| Box::new(google_translate::GT::new(app_sender)));

        for value in GLOBAL_SETTINGS.dictionaries.iter() {
            if !RE_UID.is_match(&value.uid) {
                app_message(&format!("settings.json: Failed to parse uid({})", value.uid));
                continue;
            }
            if !value.enabled {
                continue;
            }
            let d: Result<Box<dyn Dictionary>> = match value.service_type {
                ServiceType::Native => {
                    if value.uid == "dict_wiktionary_en" {
                        wiktionary_en::WDEn::new(self.app_sender, value.clone())
                        .map(|d| Box::new(d) as Box<dyn Dictionary>)
                    } else if value.uid == "dict_google" {
                        google_dict::GD::new(self.app_sender, value.clone())
                        .map(|d| Box::new(d) as Box<dyn Dictionary>)
                    } else {
                        Err(anyhow!("err"))
                    }
                },
                ServiceType::QTranslate => {
                    qt_dict::QTDict::new(self.app_sender, value.clone())
                    .map(|d| Box::new(d) as Box<dyn Dictionary>)
                },
                ServiceType::DSLDict => {
                    if !value.dict_path.is_empty() {
                        user_dict::DSLDict::new(self.app_sender, value.clone())
                        .map(|d| Box::new(d) as Box<dyn Dictionary>)
                    } else {
                        Err(anyhow!("err"))
                    }
                },
                _ => {
                    Err(anyhow!("err"))
                }
            };
            
            match d {
                Ok(d) => {
                    self.dictionaries.insert(value.uid.clone(), d);
                }
                Err(e) => {
                    app_message(&format!("{}", e));
                }
            }
        }
        //app_state.dictionaries.entry(String::from("dict_wiktionary_en")).or_insert_with(|| Box::new(wiktionary_en::WDEn::new(app_sender)));

        for value in GLOBAL_SETTINGS.tts_services.iter() {
            if !RE_UID.is_match(&value.uid) {
                app_message("settings.json: Failed to parse uid");
                panic!("Error");
            }
            if !value.enabled {
                continue;
            }

            let tts: Result<Box<dyn TTService>> = if value.service_type == ServiceType::OpenAI {
                openai_tts::OATTS::new(self.app_sender, value.clone())
                .map(|d| Box::new(d) as Box<dyn TTService>)
            } else if value.service_type == ServiceType::Sidecar && !value.command.is_empty() {
                nodejs_tts::NTTS::new(self.app_sender, value.clone())
                .map(|d| Box::new(d) as Box<dyn TTService>)
            } else if value.service_type == ServiceType::Native && value.uid == "tts_fish" {
                fish_tts::FTTS::new(self.app_sender, value.clone())
                .map(|d| Box::new(d) as Box<dyn TTService>)
            } else if value.service_type == ServiceType::Native && value.uid == "tts_google" {
                google_tts::GTTS::new(self.app_sender, value.clone())
                .map(|d| Box::new(d) as Box<dyn TTService>)
            } else {
                Err(anyhow!("err"))
            };
            match tts {
                Ok(tts) => {
                    self.tts_services.insert(value.uid.clone(), tts);
                }
                Err(e) => {
                    app_message(&format!("{}", e));
                }
            }
        }
        
        for value in GLOBAL_SETTINGS.prnn_services.iter() {
            /*if let Some(path) = &value.path && path.chars().count() > 0 {
                //
            } else*/ 
             if !RE_UID.is_match(&value.uid) {
                app_message("settings.json: Failed to parse uid");
                panic!("Error");
            }
            if !value.enabled {
                continue;
            }
            let prnn: Result<Box<dyn PRNNService>> = if value.uid == "prnn_wiki" {
                prnn_wiki::WP::new(self.app_sender, value.clone())
                .map(|d| Box::new(d) as Box<dyn PRNNService>)
            } else if value.uid == "prnn_google" {
                prnn_google::GP::new(self.app_sender, value.clone())
                .map(|d| Box::new(d) as Box<dyn PRNNService>)
            } else {
                Err(anyhow!("err"))
            };
            match prnn {
                Ok(prnn) => {
                    self.prnn_services.insert(value.uid.clone(), prnn);
                }
                Err(e) => {
                    app_message(&format!("{}", e));
                }
            }
        }
    }

    pub fn find_prev_src(&mut self, mut id: i64) -> Result<String> {
        let db_ref = &self.db;
        if !GLOBAL_SETTINGS.use_db || db_ref.is_none() {
            return Err(anyhow!("err"));
        }

        if let Some(db) = db_ref {
            if id < 1 {
                id = db.query_row(
                    "SELECT id FROM src ORDER BY updated_at DESC, id DESC LIMIT 1",
                    params![],
                    |row| {
                        let id = row.get(0)?;
                        Ok(id)
                    },
                )?;
                let src_text = db.query_row(
                    "SELECT text FROM src WHERE id = ?1",
                    params![id],
                    |row| {
                        let text = row.get(0)?;
                        Ok(text)
                    },
                );
                src_text.map_err(|e| anyhow!("{}", e))
            } else {
                let src_text = db.query_row(
                    "SELECT text FROM src WHERE (updated_at, id) < (SELECT updated_at, id FROM src WHERE id = ?1) ORDER BY updated_at DESC, id DESC LIMIT 1",
                    params![id],
                    |row| {
                        let text = row.get(0)?;
                        Ok(text)
                    },
                );
                src_text.map_err(|e| anyhow!("{}", e))
            }
        } else {
            Err(anyhow!("err"))
        }
    }
    pub fn find_next_src(&mut self, id: i64) -> Result<String> {
        let db_ref = &self.db;
        if !GLOBAL_SETTINGS.use_db || db_ref.is_none() {
            return Err(anyhow!("err"));
        }

        if let Some(db) = db_ref {
            let src_text = db.query_row(
                "SELECT text FROM src WHERE (updated_at, id) > (SELECT updated_at, id FROM src WHERE id = ?1) ORDER BY updated_at ASC, id ASC LIMIT 1",
                params![id],
                |row| {
                    let text = row.get(0)?;
                    Ok(text)
                },
            );
            src_text.map_err(|e| anyhow!("{}", e))
        } else {
            Err(anyhow!("err"))
        }
    }
    

    pub fn get_fav_entries(&mut self) -> Result<Vec<TranslSource>> {
        let db_ref = &self.db;
        if !GLOBAL_SETTINGS.use_db || db_ref.is_none() {
            return Err(anyhow!("no db support"));
        }

        if let Some(db) = db_ref {
            let mut data_pr = db.prepare(
                "SELECT id, text FROM src WHERE src.fav = TRUE ORDER BY id DESC LIMIT 500", //TODO: limit from settings
            )?;

            let data = data_pr.query_map([], |row| {
                Ok(TranslSource {
                    id: row.get(0)?,
                    text: row.get(1)?,
                })
            })?;

            let mut transl_arr: Vec<TranslSource> = Vec::new();

            for item in data {
                let item = item?;
                let mut row = item.text.chars().take(55).collect::<String>().replace("\n", " ");
                if row.chars().count() > 50 {
                    row.push_str("...");
                }
                transl_arr.push(TranslSource {id: item.id, text: row});
            }

            //self.app_sender.send(AppEvent::UpdateFavBrowserView(transl_arr));
            Ok(transl_arr)
        } else {
            Err(anyhow!("no db support"))
        }
    }

    pub fn get_history_entries(&mut self) -> Result<Vec<TranslSource>> {
        let db_ref = &self.db;
        if !GLOBAL_SETTINGS.use_db || db_ref.is_none() {
            return Err(anyhow!("no db support"));
        }

        if let Some(db) = db_ref {
            let mut data_pr = db.prepare(
                "SELECT id, text FROM src ORDER BY updated_at DESC LIMIT 100", //TODO: limit from settings
            )?;

            let data = data_pr.query_map([], |row| {
                Ok(TranslSource {
                    id: row.get(0)?,
                    text: row.get(1)?,
                })
            })?;

            let mut transl_arr: Vec<TranslSource> = Vec::new();

            for item in data {
                let item = item?;
                let mut row = item.text.chars().take(55).collect::<String>().replace("\n", " ");
                if row.chars().count() > 50 {
                    row.push_str("...");
                }
                transl_arr.push(TranslSource {id: item.id, text: row});
            }

            //self.app_sender.send(AppEvent::UpdateHistoryBrowserView(transl_arr));
            Ok(transl_arr)
        } else {
            Err(anyhow!("no db support"))
        }
    }

    pub fn get_tts_entries(&mut self, src_id: i32) -> Result<(String, Vec<TTSource>, Vec<PRNNSource>)> {
        let db_ref = &self.db;
        if !GLOBAL_SETTINGS.use_db || db_ref.is_none() {
            return Err(anyhow!("no db support"));
        }
        
        if let Some(db) = db_ref {
            let src_text: String = db.query_row(
                "SELECT src.id, src.text FROM src 
                 WHERE src.id = ?1",
                params![src_id],
                |row| {
                    row.get(1)
                },
            )?;

            let mut data_pr = db.prepare(
                "SELECT path, tts_service_uid, tts_voice_uid FROM tts
                 WHERE src_id = :id"
            )?;
            let mut data_pr_prnn = db.prepare(
                "SELECT path, prnn_service_uid FROM prnn
                 WHERE src_id = :id"
            )?;

            let data = data_pr.query_map(&[(":id", &src_id)], |row| {
                Ok(TTSource {
                    path: row.get(0)?,
                    service: row.get(1)?,
                    voice: row.get(2)?,
                })
            })?;
            let data_prnn = data_pr_prnn.query_map(&[(":id", &src_id)], |row| {
                Ok(PRNNSource {
                    path: row.get(0)?,
                    service: row.get(1)?,
                })
            })?;

            let mut tts_arr: Vec<TTSource> = Vec::new();
            for item in data {
                let item = item?;
                tts_arr.push(item);
            }
            let mut prnn_arr: Vec<PRNNSource> = Vec::new();
            for item in data_prnn {
                let item = item?;
                prnn_arr.push(item);
            }
            Ok((src_text, tts_arr, prnn_arr))
            //self.app_sender.send(AppEvent::UpdateTTSBrowser(src_text, tts_arr, prnn_arr));
        } else {
            Err(anyhow!("no db support"))
        }
        //Ok(())
    }

    pub fn set_src_text(&mut self, text: &str, is_dict: bool, should_update: bool) -> Result<()> {

        self.app_sender.send(AppEvent::ClearUi(is_dict));
        let (text, src_id, is_fav) = self.insert_src(text, should_update)?;
        if !is_dict {
            self.src_id = src_id;
        } else {
            self.src_id_dict = src_id;
        }
        

        if is_dict {
            self.src_text_dict = text;
            let state = UIStateDict {
                src_id: None,
                src_text_dict: self.src_text_dict.clone(),
                dict_uid: None,
                dict_name: None,
                src: None, 
                target: None, 
                dict_text: None,
                is_fav: Some(is_fav),
            };
            self.app_sender.send(AppEvent::UpdateUiDict(state, true));
        } else {
            self.src_text = text;
            let state = UIState {
                src_text: self.src_text.clone(),
                tr_uid: None,
                translator: None, 
                src: None, 
                target: None, 
                translation_text: None,
                is_fav: Some(is_fav)
            };
            self.app_sender.send(AppEvent::UpdateUi(state, true));
        }
        

        Ok(())
    }

    pub fn translate(&mut self, fail_if_not_exist: bool, force: bool) -> Result<()> {

        self.app_sender.send(AppEvent::ClearUi(false));

        let selected_text = self.src_text.clone();
        if selected_text.chars().count() < GLOBAL_SETTINGS.source_text_min_length {
            return Err(anyhow!("source text is too short"));
        }

        let mut target_lang = self.selected_target.clone();
        let mut supports_language_detection = true;

        if let Some(tr) = self.translators.get(&self.selected_translator) {
            supports_language_detection = tr.get_opts().supports_language_detection;
        }

        let lng_detected = {
            let info = whatlang::detect(selected_text.as_str()).ok_or(anyhow!("whatlang error"))?;
            if info.is_reliable() {
                //let qwe = format!("Language detected as {}", info.lang().eng_name());
                //self.app_sender.send(AppEvent::SetStatus(qwe.into_boxed_str(), false, false));
                Lang::from_str(info.lang().code()).unwrap_or(Lang::En)
            } else if !force {
                //if not forced, check cache for any existing translation; get last entry
                if let Some(lng) = self.get_last_detected_lang(self.src_id) {
                    lng
                } else {
                    self.selected_src.clone()
                }
                //self.app_sender.send(AppEvent::SetStatus("selected text is too short to detect the language".into(), false, false));
            } else {
                self.selected_src.clone()
            }

            /*if selected_text.chars().count() > 55 {
                let lang_detect_result = whichlang::detect_language(selected_text.clone().as_str());
                src_lang = Lang::from_str(lang_detect_result.three_letter_code()).unwrap_or(Lang::En);
                //src_lang = lng;

                let qwe = format!("src lang detected as {}", lang_detect_result.three_letter_code());
                self.app_sender.send(AppEvent::SetStatus(qwe.into_boxed_str()));
            } else {
                self.app_sender.send(AppEvent::SetStatus("selected text is too short to detect the language; previously selected lang-pair was used".into()));
            }*/
        };
        

        let src_lang = if self.selected_src == Lang::Auto && !supports_language_detection {
            lng_detected.clone()
        } else {
            self.selected_src.clone()
        };

        if lng_detected != Lang::Auto && lng_detected == target_lang && GLOBAL_SETTINGS.switch_target_lang {
            target_lang = if let Some(value) = GLOBAL_SETTINGS.pinned_src_languages.iter().find(|&s| s != "auto") {
                Lang::from_str(value).unwrap_or(Lang::En)
            } else {
                Lang::En
            }
        }

        let cached_transl = if force {
            None
        } else {
            self.check_transl_cache(
                self.src_id, 
                &self.selected_translator, 
                src_lang.as_ref(), 
                target_lang.as_ref()
            )
        };

        match cached_transl { 
            Some(t) => {
                let tr_uid = self.selected_translator.clone();
                let mut tr_name = "".to_string();
                if let Some(tr) = self.translators.get(tr_uid.as_str()) {
                    tr_name = tr.get_name().to_string();
                }
                self.app_sender.send(AppEvent::UpdateUi(UIState {
                    src_text: selected_text,
                    tr_uid: Some(tr_uid), 
                    translator: Some(tr_name), 
                    src: t.1.clone(), 
                    target: t.2.clone(),
                    translation_text: Some(t.0),
                    is_fav: None
                }, false));
            }
            None => {
                if fail_if_not_exist {
                    //self.app_sender.send(AppEvent::SetStatus("no cached results".into(), true, false));
                    return Err(anyhow!("no cached translations"));
                } else if let Some(translator) = self.translators.get_mut(self.selected_translator.as_str()) {
                    let is_stoppable = translator.get_opts().service_type == ServiceType::Sidecar;
                    self.app_sender.send(AppEvent::SetWaiting(Some("translate".to_string()), false, is_stoppable));
                    
                    translator.translate(
                        self.src_id, 
                        selected_text, 
                        src_lang.clone(), 
                        target_lang.clone()
                    );
                } else {
                    //self.app_sender.send(AppEvent::SetStatus("selected translation service is not exist".into(), true));
                    return Err(anyhow!("selected translation service is not exist"));
                }
            }
        };

        Ok(())
    }

    pub fn request_dict_entry(&mut self, fail_if_not_exist: bool, force: bool) -> Result<()> {
        self.app_sender.send(AppEvent::ClearUi(true));
        //let lang_detect = isolang::Language::from_639_3(lang_detect_result.three_letter_code()).unwrap().to_639_1().unwrap();
        if !fail_if_not_exist {
            self.app_sender.send(AppEvent::SetWaiting(None, true, false));
        }
        
        let selected_text = self.src_text_dict.clone();
        if selected_text.chars().count() > GLOBAL_SETTINGS.dict_request_max_length {
            return Err(anyhow!("source text is too long"));
        }
        //let (selected_text, src_id, is_fav) = self.insert_src(selected_text.as_str())?;

        let mut src_lang = self.selected_src.clone();
        let mut target_lang = self.selected_target.clone();

        if src_lang == Lang::Auto {
            let info = whatlang::detect(selected_text.as_str()).ok_or(anyhow!("whatlang error"))?;
            //dprintln!("{:?}", info.lang().code()); dprintln!("{:?}", info.is_reliable());
            if info.is_reliable() {
                let lng = Lang::from_str(info.lang().code()).unwrap_or(Lang::En);
                if lng == target_lang {
                    target_lang = src_lang;
                    src_lang = lng;
                } else {
                    src_lang = lng;
                }

                let qwe = format!("Language detected as {}", info.lang().code());
                self.app_sender.send(AppEvent::SetStatus(qwe.into_boxed_str(), false, true));
            }
        }


        let dict_entry = if force {
            None
        } else {
            self.check_dict_cache(self.src_id_dict, &self.selected_dict, src_lang.as_ref(), target_lang.as_ref())
        };

        match dict_entry {
            Some(t) => {
                let dict_uid = self.selected_dict.clone();
                let mut dict_name = "".to_string();
                if let Some(d) = self.dictionaries.get(dict_uid.as_str()) {
                    dict_name = d.get_name().to_string();
                }
                self.app_sender.send(AppEvent::UpdateUiDict(UIStateDict {
                    src_id: Some(self.src_id_dict),
                    src_text_dict: selected_text,
                    dict_uid: Some(dict_uid), 
                    dict_name: Some(dict_name), 
                    src: t.1.clone(), 
                    target: t.2.clone(), 
                    dict_text: Some(t.0),
                    is_fav: None,
                }, false));
            }
            None => {
                if fail_if_not_exist && !force {
                    //self.app_sender.send(AppEvent::SetStatus("no cached results".into(), true, true));
                    return Err(anyhow!("no cached results for selected dictionary"));
                } else if let Some(dict) = self.dictionaries.get_mut(self.selected_dict.as_str()) {
                    dict.translate(
                        self.src_id_dict,
                        selected_text,
                        src_lang.clone(),
                        target_lang.clone()
                    );
                } else {
                    return Err(anyhow!("selected dict service is not exist"));
                }
            }
        };

        Ok(())
    }
    
    pub fn run_tts(&mut self, src_text: Option<String>, service: Option<String>, voice: Option<String>) -> Result<()> {
        let selected_tts_service = service.unwrap_or(self.selected_tts_service.clone());
        let selected_tts_voice = voice.unwrap_or(self.selected_tts_voice.clone());
        let src_text = src_text.unwrap_or(self.src_text.clone());
        let (text, src_id, _is_fav) = self.insert_src(&src_text, false)?;
        let tts_file = self.check_tts_cache(src_id, &selected_tts_service, &selected_tts_voice);

        match tts_file {
            Ok(tr) => {
                let filename = tr.to_string();
                self.app_sender.send(AppEvent::PlayAudio(filename, false));
            }
            Err(_) => {
                if text.chars().count() < 2 {
                    self.app_sender.send(AppEvent::SetStatus("TTS error: text is too short".into(), false, false));
                    return Err(anyhow!("TTS error: text is too short"));
                }
                
                let detected_lang = self.get_last_detected_lang(src_id);
                let lang =  if let Some(lng) = detected_lang {
                    lng
                } else if self.selected_src.as_ref() == "auto" {
                    Lang::En
                } else {
                    self.selected_src.clone()
                };
                if let Some(engine) = self.tts_services.get_mut(&selected_tts_service) {
                    let is_stoppable = engine.get_opts().service_type == ServiceType::Sidecar;
                    self.app_sender.send(AppEvent::SetWaiting(None, false, is_stoppable));
                    let _ = engine.generate(
                        text.clone(), 
                        src_id, 
                        selected_tts_voice,
                        lang
                    );
                } else {
                    dprintln!("error");
                }
            }
        }
        app::awake();
        Ok(())
    }
    
    pub fn check_tts_cache(&self, src_id: i64, selected_tts_engine: &str, selected_tts_voice: &str) -> Result<String> {
        let db_ref = &self.db;
        if !GLOBAL_SETTINGS.use_db || db_ref.is_none() {
            return Err(anyhow!("db support is off"));
        }
        if let Some(db) = db_ref {
            let tts = db.query_row(
                "SELECT path FROM tts 
                 WHERE src_id = ?1 AND tts_service_uid = ?2 AND tts_voice_uid = ?3",
                params![src_id, selected_tts_engine, selected_tts_voice],
                |row| {
                    let text = row.get(0)?;
                    Ok(text)
                },
            );

            match tts {
                Ok(t) => {
                    dprintln!("tts found");
                    let audio_path = format!(r"tts_cache\{t}");
                    let working_dir = std::env::current_dir()?;
                    match working_dir.join(audio_path).try_exists() {
                        Ok(true) => Ok(t),
                        Ok(false) => Err(anyhow!("tts not found (fs erroe)")),
                        Err(_e) => Err(anyhow!("tts not found")),
                    }
                }
                Err(_) => {
                    Err(anyhow!("tts db-entry not found"))
                }
            }
        } else {
            Err(anyhow!("db"))
        }
    }

    pub fn run_prnn(&mut self, index: i32, force: bool, selected_prnn_source: Option<String>) -> Result<()> {
        let selected_prnn_source = selected_prnn_source.unwrap_or(self.selected_prnn_source.clone());
        let (text, src_id, _is_fav) = self.insert_src(&self.src_text_dict, false)?;
        let tts_file = if !force {
            self.check_prnn_cache(src_id, &selected_prnn_source, index)
        } else {
            Err(anyhow!("forced"))
        };

        match tts_file {
            Ok(f) => {
                self.app_sender.send(AppEvent::PlayAudio(f, true));
            }
            Err(_) => {
                if text.chars().count() < 1 {
                    self.app_sender.send(AppEvent::SetStatus("TTS error: text is too short".into(), false, true));
                    return Err(anyhow!("TTS error: text is too short"));
                }
                if text.chars().count() > GLOBAL_SETTINGS.dict_request_max_length {
                    return Err(anyhow!("source text is too long"));
                }

                self.app_sender.send(AppEvent::SetWaiting(None, true, false));
                let detected_lang = self.get_last_detected_lang(src_id);
                if let Some(engine) = self.prnn_services.get_mut(selected_prnn_source.clone().as_str()) {
                    let lang =  if let Some(lng) = detected_lang {
                        lng
                    } else if self.selected_src.as_ref() == "auto" {
                        Lang::En
                    } else {
                        self.selected_src.clone()
                    };

                    let _ = engine.generate(
                        text.clone(), 
                        lang,
                        src_id, 
                    );
                } else {
                    dprintln!("error");
                }
            }
        }
        app::awake();
        Ok(())
    }

    pub fn check_prnn_cache(&self, src_id: i64, selected_prnn_source: &str, index: i32) -> Result<String> {
        let db_ref = &self.db;
        if !GLOBAL_SETTINGS.use_db || db_ref.is_none() {
            return Err(anyhow!("db support is off"));
        }

        if let Some(db) = db_ref {
            let mut data_pr_prnn = db.prepare(
                "SELECT path, prnn_service_uid FROM prnn
                 WHERE src_id = :id AND prnn_service_uid = :prnn_src_uid"
            )?;
            let data_prnn = data_pr_prnn.query_map(&[(":id", &src_id as &dyn ToSql), (":prnn_src_uid", &selected_prnn_source as &dyn ToSql)], |row| {
                Ok(PRNNSource {
                    path: row.get(0)?,
                    service: row.get(1)?,
                })
            })?;
            let mut prnn_arr: Vec<PRNNSource> = Vec::new();
            for item in data_prnn {
                let item = item?;
                prnn_arr.push(item);
            }
            let index = if index < 0 {
                0_usize
            } else {
                index as usize
            };
            if prnn_arr.is_empty() {
                return Err(anyhow!("no pronunciation found"));
            }
            let current_index = index % prnn_arr.len();
            let tts = prnn_arr.get(current_index).ok_or(anyhow!("error"))?;
            let tts = tts.path.clone();
            let audio_path = format!(r"tts_cache\{tts}");
            let working_dir = std::env::current_dir()?;
            match working_dir.join(audio_path).try_exists() {
                Ok(true) => Ok(tts),
                Ok(false) => Err(anyhow!("pronunciation not found (fs error)")),
                Err(e) => Err(e.into()),
            }
        } else {
            Err(anyhow!("db"))
        }
    }
    
    pub fn check_transl_cache(&self, src_id: i64, selected_translator: &str, src_lang: &str, target_lang: &str) -> Option<(String, Option<Lang>, Option<Lang>)> {
        let db_ref = &self.db;
        if !GLOBAL_SETTINGS.use_db || db_ref.is_none() {
            return None;
        }
        if let Some(db) = db_ref {
            let transl = if src_lang != "auto" { 
                db.query_row(
                    "SELECT text FROM transl 
                     WHERE src_id = ?1 AND transl_service_uid = ?2 AND src = ?3 AND target = ?4",
                    params![src_id, selected_translator, src_lang, target_lang],
                    |row| {
                        let text = row.get(0)?;
                        Ok((
                            text, 
                            Some(Lang::from_str(src_lang).unwrap_or(Lang::En)), 
                            Some(Lang::from_str(target_lang).unwrap_or(Lang::Ru))
                        ))
                    },
                )
            } else {
                db.query_row(
                    "SELECT text, src FROM transl 
                     WHERE src_id = ?1 AND transl_service_uid = ?2 AND target = ?3",
                    params![src_id, selected_translator, target_lang],
                    |row| {
                        let text = row.get(0)?;
                        let _src_lang: String = row.get(1)?;
                        let src_lang = _src_lang.as_str();
                        Ok((
                            text, 
                            Some(Lang::from_str(src_lang).unwrap_or(Lang::En)), 
                            Some(Lang::from_str(target_lang).unwrap_or(Lang::Ru))
                        ))
                    },
                )
            };
            transl.ok()
        } else {
            None
        }
    }

    pub fn check_dict_cache(&self, src_id: i64, selected_dict: &str, src_lang: &str, target_lang: &str) -> Option<(String, Option<Lang>, Option<Lang>)> {
        let db_ref = &self.db;
        if !GLOBAL_SETTINGS.use_db || db_ref.is_none() {
            return None;
        }
        if let Some(db) = db_ref {
            let transl = if src_lang != "auto" {
                db.query_row(
                    "SELECT text FROM dict 
                     WHERE src_id = ?1 AND dict_service_uid = ?2 AND src = ?3 AND target = ?4",
                    params![src_id, selected_dict, src_lang, target_lang],
                    |row| {
                        let text = row.get(0)?;
                        Ok((
                            text, 
                            Some(Lang::from_str(src_lang).unwrap_or(Lang::En)), 
                            Some(Lang::from_str(target_lang).unwrap_or(Lang::Ru))
                        ))
                    },
                )
            } else {
                db.query_row(
                    "SELECT text, src FROM dict 
                     WHERE src_id = ?1 AND dict_service_uid = ?2 AND target = ?3",
                    params![src_id, selected_dict, target_lang],
                    |row| {
                        let text = row.get(0)?;
                        let _src_lang: String = row.get(1)?;
                        let src_lang = _src_lang.as_str();
                        Ok((
                            text, 
                            Some(Lang::from_str(src_lang).unwrap_or(Lang::En)), 
                            Some(Lang::from_str(target_lang).unwrap_or(Lang::Ru))
                        ))
                    },
                )
            };
            let transl = if transl.is_ok() {
                transl
            } else {
                db.query_row(
                    "SELECT text FROM dict 
                     WHERE src_id = ?1 AND dict_service_uid = ?2 AND src = 'undefined' AND target = 'undefined'",
                    params![src_id, selected_dict],
                    |row| {
                        let text = row.get(0)?;
                        Ok((text, None, None))
                    },
                )
            };
            transl.ok()
        } else {
            None
        }
    } 

    pub fn insert_tts(&self, src_id: i64, tts_engine: &str, tts_voice: &str, filename: &str) -> Result<String> {
        let db_ref = &self.db;
        if !GLOBAL_SETTINGS.use_db || db_ref.is_none() {
            return Ok(filename.to_string());
        }
        if let Some(db) = db_ref {
            //let zxc = src_id.clone().to_string();
            //let path = format!(r"{zxc}_{tts_engine}_{tts_voice}");
            db.execute(
                "REPLACE INTO tts (src_id, path, tts_service_uid, tts_voice_uid) VALUES (?1, ?2, ?3, ?4)",
                params![src_id, filename, tts_engine, tts_voice],
            )?;
            dprintln!("tts inserted/replaced");
            //Ok(db.last_insert_rowid())//TODO: RETURNING clause
            Ok(filename.to_string())
        } else {
            Ok(filename.to_string())
        }
    }
    pub fn insert_prnn(&self, src_id: i64, prnn_source: &str, filename: &str) -> Result<String> {
        let db_ref = &self.db;
        if !GLOBAL_SETTINGS.use_db || db_ref.is_none() {
            return Ok(filename.to_string());
        }
        if let Some(db) = db_ref {
            db.execute(
                "REPLACE INTO prnn (src_id, path, prnn_service_uid) VALUES (?1, ?2, ?3)",
                params![src_id, filename, prnn_source],
            )?;
            dprintln!("prnn inserted/replaced");
            //Ok(db.last_insert_rowid())//TODO: RETURNING clause
            Ok(filename.to_string())
        } else {
            Ok(filename.to_string())
        }
    }

    pub fn insert_transl(&self, tr_result: TranslResult) -> Result<i64> {
        let TranslResult {src_id, text: _, tr_uid, src, target, translation_text} = tr_result;
        let tr_uid = tr_uid.as_str(); 
        let src = src.as_ref();
        let target = target.as_ref();
        let translation_text = translation_text.as_str();

        let db_ref = &self.db;
        if !GLOBAL_SETTINGS.use_db || db_ref.is_none() {
            return Ok(0);
        }
        if let Some(db) = db_ref {
            // db.execute(
            //     "UPDATE src SET updated_at = unixepoch() WHERE id = ?1",
            //     params![src_id],
            // )?;
            db.execute(
                "REPLACE INTO transl (src_id, transl_service_uid, src, target, text) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![src_id, tr_uid, src, target, translation_text],
            )?;
            dprintln!("transl inserted/replaced");
            
            Ok(db.last_insert_rowid()) //TODO: RETURNING clause
        } else {
            Ok(0)
        }
    }
    pub fn insert_dict_entry(&self, dict_result: DictResult) -> Result<i64> {
        let db_ref = &self.db;
        if !GLOBAL_SETTINGS.use_db || db_ref.is_none() {
            return Ok(0);
        }
        let DictResult {src_id, dict_uid, text, src, target} = dict_result;
        let dict_uid = dict_uid.as_str();
        let text = text.as_str();

        if let Some(db) = db_ref {
            //let selected_translator = selected_translator;
            //let src = src.as_ref();
            //let target = target.as_ref();

            // db.execute(
            //     "UPDATE src SET updated_at = unixepoch() WHERE id = ?1",
            //     params![src_id],
            // )?;
            if let Some(src) = src && let Some(target) = target {
                db.execute(
                    "REPLACE INTO dict (src_id, dict_service_uid, src, target, text) VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![src_id, dict_uid, src.as_ref(), target.as_ref(), text],
                )?;
            } else {
                db.execute(
                    "REPLACE INTO dict (src_id, dict_service_uid, src, target, text) VALUES (?1, ?2, 'undefined', 'undefined', ?3)",
                    params![src_id, dict_uid, text],
                )?;
            } 
                        
            dprintln!("dict inserted/replaced");
            Ok(db.last_insert_rowid())//TODO: RETURNING clause
        } else {
            Ok(0)
        }
    }

    pub fn insert_src(&self, text: &str, should_update: bool) -> Result<(String, i64, bool)> {
        let text = text.replace("\r\n", "\n");

        //remove hardcoded line-breaks
        let request_limit = GLOBAL_SETTINGS.source_text_max_length; //TODO: chunking, statusbar

        let re_str_replace = &GLOBAL_SETTINGS.re_str_replace;
        let text = if let Some(re) = &self.src_preprocessing_regex 
            && !re_str_replace.is_empty() {
                re.replace_all(&text, re_str_replace).to_string()
        } else {
            text
        };
        //let re = Regex::new(r"\n(?=[a-z])")?;
        //let text = re.replace_all(&text, re_str_replace).to_string();
        let text = text.unicode_truncate(request_limit).0.trim().to_string();

        if text.chars().count() < 1 {
            return Err(anyhow!("source text is too short"));
        }

        let db_ref = &self.db;
        if !GLOBAL_SETTINGS.use_db || db_ref.is_none() {
            return Ok((text, 0, false));
        }

        if let Some(db) = db_ref {
            let hash = XxHash32::oneshot(SEED, text.as_bytes());

            let src_id = db.query_row(
                "SELECT id, fav FROM src 
                 WHERE hash = ?1 AND text = ?2",
                params![hash, text],
                |row| {
                    let id = row.get(0)?;
                    let fav = row.get(1)?;
                    Ok((id, fav))
                },
            );

            match src_id {
                Ok((id, fav)) => {
                    dprintln!("cached src found");
                    if should_update {
                        db.execute(
                            "UPDATE src SET updated_at = unixepoch() WHERE id = ?1",
                            params![id],
                        )?;
                    }
                    Ok((text, id, fav))
                }
                Err(_) => {
                    db.execute(
                        "INSERT INTO src (text, hash, updated_at) VALUES (?1, ?2, unixepoch())",
                        params![text, hash],
                    )?;
                    dprintln!("src inserted");
                    Ok((text, db.last_insert_rowid(), false)) //TODO: RETURNING clause
                }
            } 
        } else {
            Ok((text, 0, false))
        }
    }

    pub fn toggle_fav(&self, text: &str, is_dict: bool) -> Result<()> {
        //let mut src_id = 0;
        /*if let Some(t) = text {
            src_id = self.insert_src(t.as_str())?.0;
        } else {
            src_id = self.insert_src(self.src_text.as_str())?.0;
        }*/
        let src_id = self.insert_src(text, false)?.1;

        let db_ref = &self.db;
        if !GLOBAL_SETTINGS.use_db || db_ref.is_none() {
            return Ok(());
        }

        if let Some(db) = db_ref {
            let is_fav: bool = db.query_row(
                "SELECT fav FROM src 
                 WHERE id = ?1",
                params![src_id],
                |row| {
                    let text = row.get(0)?;
                    Ok(text)
                },
            ).unwrap_or(false);

            db.execute(
                "UPDATE src SET fav = ?2 WHERE id = ?1",
                params![src_id, !is_fav],
            )?;

            if !is_dict {
                let state = UIState {
                    src_text: text.to_string(),
                    tr_uid: None,
                    translator: None, 
                    src: None, 
                    target: None, 
                    translation_text: None,
                    is_fav: Some(!is_fav)
                };
                self.app_sender.send(AppEvent::UpdateUi(state, false));
            } else {
                let state = UIStateDict {
                    src_id: None,
                    src_text_dict: text.to_string(),
                    dict_uid: None,
                    dict_name: None,
                    src: None,
                    target: None,
                    dict_text: None,
                    is_fav: Some(!is_fav),
                };
                self.app_sender.send(AppEvent::UpdateUiDict(state, false));
            }
            
            //self.app_sender.send(AppEvent::SetUiFavState(!is_fav));

            Ok(())
        } else {
            Ok(())
        }
    }

    pub fn get_last_detected_lang(&self, src_id: i64) -> Option<Lang> {
        let db_ref = &self.db;
        if !GLOBAL_SETTINGS.use_db || db_ref.is_none() {
            return None;
        }

        if let Some(db) = db_ref {
            let lang = db.query_row(
                "SELECT src FROM (
                    SELECT src FROM transl WHERE src_id = ?1 AND src != 'auto' AND src != 'undefined' ORDER BY rowid DESC LIMIT 1
                )
                UNION ALL
                SELECT src FROM (
                    SELECT src FROM dict WHERE src_id = ?1 AND src != 'auto' AND src != 'undefined' ORDER BY rowid DESC LIMIT 1
                )", 
                params![src_id],
                |row| {
                    let src_lang: String = row.get(0)?;
                    Ok(
                       Lang::from_str(&src_lang).unwrap_or(Lang::En)
                    )
                },
            );
            lang.ok()
        } else {
            None
        }
    }

    pub fn init_db(&self) -> Result<()> {
        //dprintln!("open_db");
        let db_ref = &self.db;
        if !GLOBAL_SETTINGS.use_db || db_ref.is_none() {
            self.app_sender.send(AppEvent::SetStatus("no db support, caching will not work".into(), false, false));
            return Ok(());
        }

        if let Some(db) = db_ref {
            db.execute(
                "CREATE TABLE IF NOT EXISTS src (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    hash INTEGER NOT NULL,
                    fav INTEGER DEFAULT 0,
                    text TEXT NOT NULL,
                    updated_at INTEGER,
                    comment TEXT
                )",
                (),
            )?;

            db.execute(
                "CREATE INDEX IF NOT EXISTS src_hash_index ON src (hash)",
                (),
            )?;

            let mut stmt = db.prepare("PRAGMA table_info(src)")?;
            let column_names: Vec<String> = stmt
                .query_map([], |row| row.get(1))?
                .collect::<std::result::Result<Vec<String>, _>>()?; //rusqlite::Error
            if !column_names.iter().any(|name| name == "updated_at") {
                db.execute("ALTER TABLE src ADD COLUMN updated_at INTEGER", [])?;
            }
            db.execute(
                "CREATE INDEX IF NOT EXISTS src_upd_index ON src (updated_at)",
                (),
            )?;

            db.execute(
                "CREATE TABLE IF NOT EXISTS transl (
                    src_id INTEGER NOT NULL,
                    text TEXT NOT NULL,
                    src TEXT NOT NULL,
                    target TEXT NOT NULL,
                    transl_service_uid TEXT NOT NULL,
                    PRIMARY KEY (src_id, transl_service_uid, src, target)
                    FOREIGN KEY (src_id) REFERENCES src (id) ON DELETE CASCADE
                )",
                (),
            )?;

            db.execute(
                "CREATE TABLE IF NOT EXISTS tts (
                    src_id INTEGER NOT NULL,
                    path TEXT NOT NULL,
                    tts_service_uid TEXT NOT NULL,
                    tts_voice_uid TEXT NOT NULL,
                    PRIMARY KEY (src_id, tts_service_uid, tts_voice_uid)
                    FOREIGN KEY (src_id) REFERENCES src (id) ON DELETE CASCADE
                )",
                (),
            )?;

            db.execute(
                "CREATE TABLE IF NOT EXISTS prnn (
                    src_id INTEGER NOT NULL,
                    path TEXT NOT NULL,
                    prnn_service_uid TEXT NOT NULL,
                    PRIMARY KEY (src_id, path, prnn_service_uid)
                    FOREIGN KEY (src_id) REFERENCES src (id) ON DELETE CASCADE
                )",
                (),
            )?;

            db.execute(
                "CREATE TABLE IF NOT EXISTS dict (
                    src_id INTEGER NOT NULL,
                    text TEXT NOT NULL,
                    dict_service_uid TEXT NOT NULL,
                    src TEXT NOT NULL,
                    target TEXT NOT NULL,
                    PRIMARY KEY (src_id, dict_service_uid, src, target)
                    FOREIGN KEY (src_id) REFERENCES src(id) ON DELETE CASCADE
                )",
                (),
            )?;
        };
        Ok(())
    }

}