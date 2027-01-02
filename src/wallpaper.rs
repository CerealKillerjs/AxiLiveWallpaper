//! The window with the background: behind the icons, or a preview.

use std::sync::Once;

use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::{BLACK_BRUSH, GetStockObject, HBRUSH},
        UI::{HiDpi::*, WindowsAndMessaging::*},
    },
    core::{PCWSTR, w},
};

use crate::{
    desktop::{self, Target},
    instance,
    player::{Place, Player},
    settings::Settings,
};

/// Posted to the owner when the user closes the preview. `wparam` is the id.
pub const WM_PREVIEW_CLOSED: u32 = WM_APP + 2;

const CLASS: PCWSTR = w!("AxiWave");

pub struct Wallpaper {
    pub id: usize,
    window: HWND,
    // The player ends before its window does; see `drop`.
    player: Option<Player>,
    layer: Option<(Target, RECT)>,
    settings: Settings,
    pub paused: bool,
}

/// What the window procedure needs to know about its preview.
struct Link {
    owner: HWND,
    id: usize,
    player: *const Player,
}

impl Wallpaper {
    pub fn on_desktop(owner: HWND, id: usize, settings: Settings) -> Result<Box<Self>, String> {
        let target = desktop::probe()?;
        let bounds = desktop::bounds(settings.all_screens);
        // Created without WS_VISIBLE, so nothing shows until it is in its layer.
        let ex = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT;
        let window = create(ex, w!("AXI Live Wallpaper"), WS_POPUP | WS_CLIPCHILDREN, bounds, None)?;
        let mut wallpaper = Box::new(Self {
            id,
            window,
            player: None,
            layer: None,
            settings,
            paused: false,
        });
        target.attach(window, bounds)?;
        // The layered window holds a normal one, where Direct3D can hand frames without copies.
        let size = size(&bounds);
        let inside = RECT {
            left: 0,
            top: 0,
            right: size.0 as i32,
            bottom: size.1 as i32,
        };
        let canvas = create(WS_EX_NOACTIVATE, w!(""), WS_CHILD | WS_VISIBLE, inside, Some(window))?;
        let _ = unsafe { ShowWindow(window, SW_SHOWNOACTIVATE) };
        target.position(window, bounds)?;
        wallpaper.layer = Some((target, bounds));
        let place = desktop_place(window, &bounds);
        wallpaper.play(canvas, owner, place)?;
        Ok(wallpaper)
    }

    pub fn preview(owner: HWND, id: usize, settings: Settings) -> Result<Box<Self>, String> {
        // The lights follow the desktop, and two waves would fight for them.
        let settings = Settings {
            lights: false,
            ..settings
        };
        let dpi = unsafe { GetDpiForWindow(owner) }.max(96) as i32;
        let mut r = RECT {
            left: 0,
            top: 0,
            right: 960 * dpi / 96,
            bottom: 540 * dpi / 96,
        };
        let style = WS_OVERLAPPEDWINDOW;
        let _ = unsafe { AdjustWindowRectExForDpi(&mut r, style, false, WS_EX_LEFT, dpi as u32) };
        crate::panel::center(owner, &mut r);
        let window = create(WS_EX_LEFT, w!("AXI - Vista previa"), style, r, None)?;
        let mut wallpaper = Box::new(Self {
            id,
            window,
            player: None,
            layer: None,
            settings,
            paused: false,
        });
        let _ = unsafe { ShowWindow(window, SW_SHOW) };
        wallpaper.play(window, owner, window_place(window, client_size(window)))?;
        let link = Box::new(Link {
            owner,
            id,
            player: wallpaper.player.as_ref().unwrap(),
        });
        unsafe { SetWindowLongPtrW(window, GWLP_USERDATA, Box::into_raw(link) as isize) };
        Ok(wallpaper)
    }

    fn play(&mut self, canvas: HWND, owner: HWND, place: Place) -> Result<(), String> {
        // Nobody waits half an hour in front of the preview.
        let hurry = self.layer.is_none();
        let player = Player::new(canvas, owner, self.id, self.settings, place, hurry).map_err(|e| e.message())?;
        self.player = Some(player);
        Ok(())
    }

    /// It takes its colours to the lights of the computer.
    pub fn lights(&self) -> bool {
        self.settings.lights
    }

    fn player(&self) -> &Player {
        self.player.as_ref().unwrap()
    }

    pub fn error(&self) -> String {
        self.player().error()
    }

    /// Once a second: follows changes of screen, and pauses while a game covers the desktop.
    pub fn watch(&mut self) -> Result<(), String> {
        let Some((target, bounds)) = &mut self.layer else {
            return Ok(());
        };
        target.validate(self.window)?;
        let now = desktop::bounds(self.settings.all_screens);
        if now != *bounds {
            target.position(self.window, now)?;
            *bounds = now;
            let (w, h) = size(&now);
            unsafe {
                if let Ok(canvas) = GetWindow(self.window, GW_CHILD) {
                    let _ = SetWindowPos(canvas, None, 0, 0, w as i32, h as i32, SWP_NOACTIVATE | SWP_NOZORDER);
                }
            }
        }
        // Also when only the taskbar moves.
        self.player().move_to(desktop_place(self.window, &now));
        self.update_pause();
        Ok(())
    }

    pub fn update_pause(&self) {
        let covered =
            self.settings.auto_pause && self.layer.as_ref().is_some_and(|(_, bounds)| desktop::covered(*bounds));
        self.player().set_paused(self.paused || covered);
    }

    pub fn display_changed(&self) {
        self.player().display_changed();
    }
}

impl Drop for Wallpaper {
    fn drop(&mut self) {
        unsafe {
            let link = SetWindowLongPtrW(self.window, GWLP_USERDATA, 0) as *mut Link;
            if !link.is_null() {
                drop(Box::from_raw(link));
            }
            let _ = ShowWindow(self.window, SW_HIDE);
            self.player = None;
            let _ = DestroyWindow(self.window);
        }
    }
}

fn size(r: &RECT) -> (u32, u32) {
    ((r.right - r.left).max(0) as u32, (r.bottom - r.top).max(0) as u32)
}

/// On the desktop the corner is that of the main screen, below a taskbar at the top.
fn desktop_place(window: HWND, bounds: &RECT) -> Place {
    let mut free = RECT::default();
    let area = Some((&raw mut free).cast());
    let known = unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, area, Default::default()) }.is_ok();
    let free = if known { free } else { *bounds };
    Place {
        size: size(bounds),
        corner: (
            (free.right.min(bounds.right) - bounds.left).max(0) as u32,
            (free.top - bounds.top).max(0) as u32,
        ),
        dpi: unsafe { GetDpiForWindow(window) },
    }
}

fn window_place(window: HWND, size: (u32, u32)) -> Place {
    Place {
        size,
        corner: (size.0, 0),
        dpi: unsafe { GetDpiForWindow(window) },
    }
}

fn client_size(window: HWND) -> (u32, u32) {
    let mut r = RECT::default();
    let _ = unsafe { GetClientRect(window, &mut r) };
    size(&r)
}

fn create(
    ex: WINDOW_EX_STYLE,
    title: PCWSTR,
    style: WINDOW_STYLE,
    r: RECT,
    parent: Option<HWND>,
) -> Result<HWND, String> {
    static CLASS_READY: Once = Once::new();
    CLASS_READY.call_once(|| unsafe {
        RegisterClassExW(&WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(procedure),
            hInstance: instance(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hIcon: crate::panel::icon(SM_CXICON, 96),
            hIconSm: crate::panel::icon(SM_CXSMICON, 96),
            hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0),
            lpszClassName: CLASS,
            ..Default::default()
        });
    });
    let (w, h) = size(&r);
    unsafe {
        CreateWindowExW(
            ex,
            CLASS,
            title,
            style,
            r.left,
            r.top,
            w as i32,
            h as i32,
            parent,
            None,
            Some(instance()),
            None,
        )
    }
    .map_err(|e| e.message())
}

unsafe extern "system" fn procedure(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        let link = (GetWindowLongPtrW(window, GWLP_USERDATA) as *const Link).as_ref();
        match message {
            WM_CLOSE => {
                // The owner destroys it, after its player ends.
                if let Some(link) = link {
                    let _ = PostMessageW(Some(link.owner), WM_PREVIEW_CLOSED, WPARAM(link.id), LPARAM(0));
                }
                return LRESULT(0);
            }
            WM_SIZE | WM_EXITSIZEMOVE => {
                if let Some(link) = link {
                    let size = if message == WM_SIZE && wparam.0 as u32 == SIZE_MINIMIZED {
                        (0, 0)
                    } else {
                        client_size(window)
                    };
                    (*link.player).move_to(window_place(window, size));
                    (*link.player).display_changed();
                }
            }
            WM_DPICHANGED => {
                let r = &*(lparam.0 as *const RECT);
                let (w, h) = size(r);
                let _ = SetWindowPos(
                    window,
                    None,
                    r.left,
                    r.top,
                    w as i32,
                    h as i32,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                return LRESULT(0);
            }
            _ => {}
        }
        DefWindowProcW(window, message, wparam, lparam)
    }
}
