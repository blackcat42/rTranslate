use fltk::{
    app,
    enums::{Align, Color, FrameType},
    frame::Frame,
    prelude::*,
    window::Window,
};
use std::cell::{RefCell};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetWindowLongW, SetLayeredWindowAttributes, SetWindowLongW, SetWindowPos, GWL_EXSTYLE,
    HWND_TOPMOST, LWA_ALPHA, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
};

struct ToastState {
    win: Window,
    frame: Frame,
    hwnd: Option<HWND>,
    alpha: u8,
    generation: u64,
}

thread_local! {
    static TOAST: RefCell<Option<ToastState>> = const { RefCell::new(None) };
}

pub fn show_toast(text: &str) {
    let generation = TOAST.with(|cell| {
        let mut opt = cell.borrow_mut();
        let state = opt.get_or_insert_with(|| {
            let width = 100;
            let height = 25;
            let (screen_w, screen_h) = app::screen_size();
            let x = (screen_w as i32 - width) / 2;
            let y = (screen_h as i32 - height) / 2;

            let mut win = Window::new(x, y, width, height, None);
            win.set_border(false);
            win.set_color(Color::from_rgb(255, 235, 59));

            let mut frame = Frame::new(5, 5, width - 10, height - 10, "");
            frame.set_frame(FrameType::FlatBox);
            frame.set_color(Color::from_rgb(255, 235, 59));
            frame.set_label_color(Color::Black);
            //frame.set_label_size(14);
            frame.set_align(Align::Center | Align::Wrap);

            win.end();

            ToastState { win, frame, hwnd: None, alpha: 255, generation: 0 }
        });

        state.generation += 1;
        state.alpha = 255;
        state.frame.set_label(text);
        state.win.show();

        let hwnd = state.win.raw_handle() as HWND;
        state.hwnd = Some(hwnd);

        unsafe {
            let ex = GetWindowLongW(hwnd, GWL_EXSTYLE);
            SetWindowLongW(
                hwnd,
                GWL_EXSTYLE,
                ex | (WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW) as i32,
            );
            SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);
            SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                0, 0, 0, 0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
        state.generation
    });

    app::add_timeout3(1.0, move |handle| {
        if fade_step(generation) {
            app::repeat_timeout3(0.03, handle);
        } else {
            app::remove_timeout3(handle);
        }
    });
}

fn fade_step(generation: u64) -> bool {
    TOAST.with(|cell| {
        let mut opt = cell.borrow_mut();
        let Some(state) = opt.as_mut() else { return false };
        if state.generation != generation {
            return false;
        }
        state.alpha = state.alpha.saturating_sub(10);
        if state.alpha == 0 {
            state.win.hide();
            return false;
        }
        if let Some(hwnd) = state.hwnd {
            unsafe { SetLayeredWindowAttributes(hwnd, 0, state.alpha, LWA_ALPHA); }
            true
        } else {
            state.win.hide();
            false
        }
    })
}
