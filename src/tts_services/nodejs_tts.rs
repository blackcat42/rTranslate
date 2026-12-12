//TODO: async, non-blocking
use debug_print::{debug_println as dprintln};
use crate::types::{AppEvent, TTService};
use crate::settings::TTServiceOption;
use std::env;
use std::io::Write;
use std::process::{Command, Stdio};
use which::which;

use std::{thread, time::Duration};
use std::sync::{Arc };
use std::sync::atomic::{AtomicBool, Ordering};

#[allow(dead_code)]
#[allow(clippy::upper_case_acronyms)]
pub struct NTTS {
    //tx: mpsc::Sender<(String, i64)>,
    //shared_receiver: Arc<Mutex<Receiver<(String, i64)>>>,
    is_running: Arc<AtomicBool>, 
    s: fltk::app::Sender<AppEvent>,
    command: String,
    args: Vec<String>,
    options: TTServiceOption,
    kill_sender: Option<std::sync::mpsc::Sender<()>>,
}

use anyhow::{anyhow, Result};

//TODO: platform-specific
use std::os::windows::process::CommandExt;
const CREATE_NO_WINDOW: u32 = 0x08000000;

impl NTTS {
    pub fn new(s: fltk::app::Sender<AppEvent>, options: TTServiceOption) -> Result<Self> {
        //let (tx, rx) = mpsc::channel::<(String, i64)>();
        //let shared_receiver = Arc::new(Mutex::new(rx));
        if options.command.chars().count() > 0
        && !options.args.is_empty() {
            let is_running = Arc::new(AtomicBool::new(false));
            Ok(Self { is_running, s, command: options.command.clone(), args: options.args.clone(), options, kill_sender: None})
        } else {
            Err(anyhow!("error: "))
        }
    }
}

impl TTService for NTTS {
    fn terminate(&mut self) {
        if let Some(s) = self.kill_sender.take() {
            let _ = s.send(());
        }
    }
    fn is_processing(&self) -> bool {
        self.is_running.load(Ordering::SeqCst)
    }
    fn get_opts(&self) -> TTServiceOption {
        self.options.clone()
    }
    fn get_name(&self) -> &str {
        &self.options.name
    }
    fn generate(&mut self, text: String, src_id: i64, speaker_uid: String, _lang: crate::types::Lang) -> Result<()> {
        if self.is_running.load(Ordering::SeqCst) {
            self.s.send(AppEvent::Message("tts service is still running".into()));
            //self.s.send(AppEvent::SetStatus("error: tts service is still running".into(), false, false));
            return Err(anyhow!("tts service is still running"));
        }
        
        let s = self.s;
        let engine_uid = self.options.uid.clone();
        //let entry_point = self.entry_point.clone();
        let command = self.command.clone();
        let args = self.args.clone();
        let is_running = Arc::clone(&self.is_running);

        let (kill_tx, kill_rx) = std::sync::mpsc::channel();
        self.kill_sender = Some(kill_tx);
        std::thread::spawn(move || {
            
            let working_dir = env::current_dir().unwrap();
            let directory = working_dir.join(format!("extensions\\{engine_uid}"));

            let voice = speaker_uid;
            let mut child;

            //let full_path = working_dir.join(entry_point.as_str());
            //let dir_str = &full_path.parent().unwrap();
            
            let filename = format!("{src_id}_{engine_uid}_{voice}.ogg");

            if which(&command).is_ok() {
                if command.starts_with(".\\") {
                    child = Command::new(working_dir.join(&command))
                        .args(args)
                        .arg(format!("--voice={voice}"))
                        .arg(format!("--uid={filename}"))
                        .creation_flags(CREATE_NO_WINDOW)
                        .current_dir(directory)
                        .stdin(Stdio::piped())
                        .stdout(Stdio::piped())
                        .spawn().expect("Failed to spawn child process");
                } else {
                    child = Command::new(&command)
                        .args(args)
                        .arg(format!("--voice={voice}"))
                        .arg(format!("--uid={filename}"))
                        .creation_flags(CREATE_NO_WINDOW)
                        .current_dir(directory)
                        .stdin(Stdio::piped())
                        .stdout(Stdio::piped())
                        .spawn().expect("Failed to spawn child process");
                };  
            } else {
                s.send(AppEvent::SetReady(Some("error".to_string()), false));
                panic!("");
            }

            /*if which(r".\deno").is_ok() {
                    child = Command::new(working_dir.join(r".\deno"))
                        .arg("--allow-read=.")
                        .arg("--deny-net")
    					.arg("--allow-ffi=.")
    					.arg("--allow-env")
    					.arg("--allow-write=.")
    					.arg("--allow-run=../../oggenc2")
                        .arg(&full_path)
                        .arg(format!("--voice={voice}"))
                        .arg(format!("--uid={filename}"))
                        .creation_flags(CREATE_NO_WINDOW)
                        .current_dir(dir_str)
                        .stdin(Stdio::piped())
                        .stdout(Stdio::piped())
                        .spawn().expect("Failed to spawn child process");
                } else if which("deno").is_ok() {
                    child = Command::new("deno")
                        .arg("--allow-read=.")
                        .arg("--deny-net")
                        .arg("--allow-ffi=.")
                        .arg("--allow-env")
                        .arg("--allow-write=.")
                        .arg("--allow-run=../../oggenc2")
                        .arg(&full_path)
                        .arg(format!("--voice={voice}"))
                        .arg(format!("--uid={filename}"))
                        .creation_flags(CREATE_NO_WINDOW)
                        .current_dir(dir_str)
                        .stdin(Stdio::piped())
                        .stdout(Stdio::piped())
                        .spawn().expect("Failed to spawn child process");
                }/*TODO: else if which("node").is_ok() {
                    child = Command::new("node")
                        .arg(working_dir.join(r"kokoro\index.mjs"))
                        .arg(format!("--kkr-voice={voice2}"))
                        .creation_flags(CREATE_NO_WINDOW)
                        .current_dir(working_dir.join("kokoro"))
                        .stdin(Stdio::piped())
                        .stdout(Stdio::piped())
                        .spawn().expect("Failed to spawn child process");
                }*/ else {
                    panic!("");
                }*/

            let mut stdin = child.stdin.take().expect("Failed to open stdin");
            std::thread::spawn(move || {
                stdin.write_all(text.as_bytes()).expect("Failed to write to stdin");
            });
            is_running.store(true, Ordering::SeqCst);
            
            loop {
                if kill_rx.try_recv().is_ok() {
                    dprintln!("Kill signal received");
                    child.kill().unwrap();
                    child.wait().unwrap();
                    s.send(AppEvent::SetReady(Some("aborted by user".to_string()), false));
                    is_running.store(false, Ordering::SeqCst);
                    panic!("");
                    //break;
                } else if let Some(_status) = child.try_wait().unwrap() {
                    is_running.store(false, Ordering::SeqCst);
                    s.send(AppEvent::TTSave(src_id, engine_uid, voice, filename));
                    break;
                }
                thread::sleep(Duration::from_millis(300));
            }

            //child.wait().unwrap();
            //is_running.store(false, Ordering::SeqCst);
            //s.send(AppEvent::TTSave(src_id, engine_uid, voice, filename));
        });
        Ok(())
    }
}
