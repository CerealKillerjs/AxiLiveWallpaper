//! Finds the layer between the wallpaper and the desktop icons, and keeps our window in it.
//! It never sends messages to Explorer nor changes its windows.

use windows::{
    Win32::{
        Foundation::*, Graphics::Gdi::ScreenToClient, System::Threading::GetCurrentProcessId,
        UI::WindowsAndMessaging::*,
    },
    core::{BOOL, PCWSTR, w},
};

#[derive(Clone, Copy)]
pub struct Target {
    parent: HWND,
    icons: HWND,
    worker: HWND,
    /// Windows 11 24H2 and later, with the icons and the WorkerW inside Progman.
    modern: bool,
}

type Check = Result<(), String>;

fn pid(window: HWND) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(window, Some(&mut pid)) };
    pid
}

fn is_class(window: HWND, names: &[&str]) -> bool {
    let mut buffer = [0; 64];
    let length = unsafe { GetClassNameW(window, &mut buffer) } as usize;
    let class = String::from_utf16_lossy(&buffer[..length]);
    names.contains(&class.as_str())
}

fn child(parent: HWND, class: PCWSTR) -> Option<HWND> {
    unsafe { FindWindowExW(Some(parent), None, class, None) }.ok()
}

/// Whether `first` is above `second` among the children of `parent`.
fn is_above(parent: HWND, first: HWND, second: HWND) -> bool {
    let mut seen = false;
    let mut next = unsafe { GetWindow(parent, GW_CHILD) };
    while let Ok(window) = next {
        seen |= window == first;
        if window == second {
            return seen;
        }
        next = unsafe { GetWindow(window, GW_HWNDNEXT) };
    }
    false
}

pub fn probe() -> Result<Target, String> {
    let progman = unsafe { FindWindowW(w!("Progman"), None) }
        .map_err(|_| "Explorer no proporciona Progman. No se toca el escritorio.")?;
    let explorer = pid(progman);
    if let (Some(icons), Some(worker)) = (child(progman, w!("SHELLDLL_DefView")), child(progman, w!("WorkerW")))
        && pid(icons) == explorer
        && pid(worker) == explorer
        && is_above(progman, icons, worker)
    {
        return Ok(Target {
            parent: progman,
            icons,
            worker,
            modern: true,
        });
    }

    // Before that, the layer is the top-level WorkerW right below the one with the icons.
    struct Search {
        explorer: u32,
        found: Option<HWND>,
    }
    unsafe extern "system" fn visit(window: HWND, search: LPARAM) -> BOOL {
        let search = unsafe { &mut *(search.0 as *mut Search) };
        if pid(window) == search.explorer
            && child(window, w!("SHELLDLL_DefView")).is_some()
            && let Ok(next) = unsafe { GetWindow(window, GW_HWNDNEXT) }
            && is_class(next, &["WorkerW"])
            && pid(next) == search.explorer
            && child(next, w!("SHELLDLL_DefView")).is_none()
        {
            search.found = Some(next);
            return false.into();
        }
        true.into()
    }
    let mut search = Search { explorer, found: None };
    let _ = unsafe { EnumWindows(Some(visit), LPARAM(&raw mut search as isize)) };
    match search.found {
        Some(worker) => Ok(Target {
            parent: worker,
            icons: HWND::default(),
            worker,
            modern: false,
        }),
        None => Err(
            "No se encontró una capa de fondo separada segura. Usa Vista previa. No se ha modificado Explorer.".into(),
        ),
    }
}

impl Target {
    pub fn attach(&self, window: HWND, bounds: RECT) -> Check {
        unsafe {
            if !IsWindow(Some(self.parent)).as_bool() {
                return Err("Ventana propia o capa del escritorio no disponible.".into());
            }
            let style = GetWindowLongPtrW(window, GWL_STYLE) as u32;
            let style = (style | WS_CHILD.0) & !(WS_POPUP.0 | WS_CAPTION.0 | WS_THICKFRAME.0);
            SetWindowLongPtrW(window, GWL_STYLE, style as isize);
            let mut ex = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT;
            if self.modern {
                ex |= WS_EX_LAYERED;
            }
            SetWindowLongPtrW(window, GWL_EXSTYLE, ex.0 as isize);
            let embedded = SetParent(window, Some(self.parent));
            if let Err(e) = embedded {
                return Err(format!(
                    "No se pudo incrustar nuestra ventana ({}).",
                    e.code().0 & 0xffff
                ));
            }
            if self.modern && SetLayeredWindowAttributes(window, COLORREF(0), 255, LWA_ALPHA).is_err() {
                return Err("No se pudo preparar la capa opaca propia del fondo.".into());
            }
        }
        self.position(window, bounds)
    }

    pub fn position(&self, window: HWND, bounds: RECT) -> Check {
        unsafe {
            if !IsWindow(Some(self.parent)).as_bool() || GetParent(window).ok() != Some(self.parent) {
                return Err("Explorer cambió; el fondo se detiene.".into());
            }
            let mut at = POINT {
                x: bounds.left,
                y: bounds.top,
            };
            if !ScreenToClient(self.parent, &mut at).as_bool() {
                return Err("No se pudo medir el escritorio.".into());
            }
            let above = if self.modern { self.icons } else { HWND_TOP };
            let (width, height) = (bounds.right - bounds.left, bounds.bottom - bounds.top);
            let flags = SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_NOOWNERZORDER;
            SetWindowPos(window, Some(above), at.x, at.y, width, height, flags)
                .map_err(|_| "No se pudo colocar la ventana del fondo.")?;
        }
        self.validate(window)
    }

    /// Fails if Explorer has moved or rebuilt its layers.
    pub fn validate(&self, window: HWND) -> Check {
        let exists = |w: HWND| unsafe { IsWindow(Some(w)) }.as_bool();
        let inside = exists(window) && exists(self.parent) && unsafe { GetParent(window) }.ok() == Some(self.parent);
        if !inside {
            return Err("Se perdió la capa del escritorio; se cerrará solo nuestro fondo.".into());
        }
        if self.modern
            && !(exists(self.icons)
                && exists(self.worker)
                && is_above(self.parent, self.icons, window)
                && is_above(self.parent, window, self.worker))
        {
            return Err("Orden de capas no válido; se cerrará solo nuestro fondo para proteger los iconos.".into());
        }
        Ok(())
    }
}

/// The main screen, or the rectangle that covers all of them.
pub fn bounds(all_screens: bool) -> RECT {
    let metric = |m| unsafe { GetSystemMetrics(m) };
    let (left, top, width, height) = if all_screens {
        (
            metric(SM_XVIRTUALSCREEN),
            metric(SM_YVIRTUALSCREEN),
            metric(SM_CXVIRTUALSCREEN),
            metric(SM_CYVIRTUALSCREEN),
        )
    } else {
        (0, 0, metric(SM_CXSCREEN), metric(SM_CYSCREEN))
    };
    RECT {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

/// Whether another program covers `bounds`, like a game or a film.
pub fn covered(bounds: RECT) -> bool {
    unsafe {
        let window = GetForegroundWindow();
        if window.is_invalid()
            || !IsWindowVisible(window).as_bool()
            || pid(window) == GetCurrentProcessId()
            || is_class(window, &["Progman", "WorkerW", "Shell_TrayWnd", "SHELLDLL_DefView"])
        {
            return false;
        }
        let mut r = RECT::default();
        GetWindowRect(window, &mut r).is_ok()
            && r.left <= bounds.left + 2
            && r.top <= bounds.top + 2
            && r.right >= bounds.right - 2
            && r.bottom >= bounds.bottom - 2
    }
}
