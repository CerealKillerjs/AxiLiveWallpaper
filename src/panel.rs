//! The control panel and the tray icon. It looks like the panel of 0.2, drawn with plain Win32.

use std::cell::{Cell, RefCell};

use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        UI::{Controls::*, HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
    core::{PCWSTR, w},
};

use crate::{
    APP, desktop, instance,
    lights::aura,
    player::WM_PLAYER,
    settings::{self, Background, Settings},
    wallpaper::{WM_PREVIEW_CLOSED, Wallpaper},
    wave::look::{ENVIRONMENTS, Look},
    with_wide,
};

const WM_TRAY: u32 = WM_APP + 3;
/// Static text that shows & as it is.
const SS_NOPREFIX: u32 = 0x80;

const fn rgb(r: u32, g: u32, b: u32) -> COLORREF {
    COLORREF(r | g << 8 | b << 16)
}
const BACK: COLORREF = rgb(22, 28, 40);
const WHITE: COLORREF = rgb(255, 255, 255);
const SOFT: COLORREF = rgb(171, 191, 212);
/// Text of the options that do not apply.
const FADED: COLORREF = rgb(104, 116, 132);
const FIELD: COLORREF = rgb(38, 48, 62);

/// Colours of a button: normal, under the mouse, pressed, and its text when disabled.
type Tones = [COLORREF; 4];
const PLAIN: Tones = [rgb(44, 56, 74), rgb(52, 67, 88), rgb(119, 136, 163), rgb(15, 19, 26)];
const ACCENT: Tones = [rgb(32, 92, 144), rgb(38, 110, 172), rgb(107, 157, 202), rgb(11, 31, 49)];

const BACKGROUNDS: [&str; 4] = ["Onda", "Túnel", "Deriva", "Ciudad de datos"];
/// Minutes until one background turns into the next.
const TURNS: [(&str, u32); 5] = [
    ("No cambiar", 0),
    ("Cada 15 minutos", 15),
    ("Cada 30 minutos", 30),
    ("Cada hora", 60),
    ("Cada 3 horas", 180),
];
const COLORS: [&str; 13] = [
    "Enero",
    "Febrero",
    "Marzo",
    "Abril",
    "Mayo",
    "Junio",
    "Julio",
    "Agosto",
    "Septiembre",
    "Octubre",
    "Noviembre",
    "Diciembre",
    "Deriva (azul petróleo)",
];
/// The city only has the first ones.
const CITY_MOMENTS: usize = 5;
const MOMENTS: [&str; 12] = [
    "Automático",
    "Amanecer",
    "Día",
    "Atardecer",
    "Noche",
    "Negro",
    "Brillante",
    "Inicio frío",
    "Inicio juego",
    "Configuración inicial",
    "Bienvenida",
    "Música",
];
const RATES: [&str; 3] = ["30 FPS", "60 FPS", "Nativo (refresco del monitor)"];
const SCREENS: [&str; 2] = ["Monitor principal", "Todos los monitores (extendido)"];

const READY: &str = "Listo · cerrar con X oculta a la bandeja.";
const ACTIVE: &str = "Activo detrás de los iconos · X/minimizar conserva el fondo.";

// Controls. The buttons and check boxes send these ids.
const BACKGROUND: i32 = 100;
const TURN: i32 = 101;
const MONTH: i32 = 102;
const MOMENT: i32 = 103;
const RATE: i32 = 104;
const SCREEN: i32 = 105;
const PARTICLES: i32 = 106;
const CLOCK: i32 = 107;
const MONITOR: i32 = 108;
const LIGHTS: i32 = 109;
const AUTO_PAUSE: i32 = 110;
const STARTUP: i32 = 111;
/// Rows of the panel, and how many of them are lists.
const ROWS: i32 = 12;
const LISTS: i32 = 6;
const PREVIEW: i32 = 112;
const APPLY: i32 = 113;
const STOP: i32 = 114;
const PAUSE: i32 = 115;
const HIDE: i32 = 116;
const EXIT: i32 = 117;
const STATUS: i32 = 120;
const SUBTITLE: i32 = 121;
const TITLE: i32 = 122;
const LABELS: i32 = 130;
// Tray menu.
const SHOW: i32 = 200;

// Timers.
const START_IN_TRAY: usize = 1;
const FIND_LAYER: usize = 2;
const WATCH: usize = 3;

struct Fonts {
    text: HFONT,
    title: HFONT,
    /// For the lists, whose text 0.2 rounded to a slightly smaller size.
    list: HFONT,
    /// Heights of a line of `text` and `list`.
    line: i32,
    list_line: i32,
}

pub struct Panel {
    window: HWND,
    dpi: Cell<i32>,
    fonts: RefCell<Fonts>,
    back: HBRUSH,
    field: HBRUSH,
    /// The button under the mouse.
    hot: Cell<HWND>,
    /// Explorer sends it when it starts again and the tray is empty.
    taskbar_created: u32,
    loaded: Settings,
    wallpaper: RefCell<Option<Box<Wallpaper>>>,
    preview: RefCell<Option<Box<Wallpaper>>>,
    next_id: Cell<usize>,
    /// Id of the wave that has not drawn its first frame yet.
    starting: Cell<Option<usize>>,
    /// Attempts left to find the desktop layer after signing in.
    attempts: Cell<u32>,
    /// Started by itself, so problems are told from the tray.
    unattended: Cell<bool>,
    // Kept until the panel ends, because the tray uses it.
    tray_icon: HICON,
}

impl Panel {
    /// Creates the panel, visible unless it starts in the tray.
    pub fn open(in_tray: bool) -> Result<Box<Self>, String> {
        unsafe {
            let _ = InitCommonControlsEx(&INITCOMMONCONTROLSEX {
                dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
                dwICC: ICC_STANDARD_CLASSES,
            });
            RegisterClassExW(&WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(procedure),
                hInstance: instance(),
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                lpszClassName: w!("AxiPanel"),
                ..Default::default()
            });
            let style = WS_OVERLAPPEDWINDOW & !WS_MAXIMIZEBOX | WS_CLIPCHILDREN;
            let window = CreateWindowExW(
                WS_EX_CONTROLPARENT,
                w!("AxiPanel"),
                w!("AXI Live Wallpaper"),
                style,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(instance()),
                None,
            )
            .map_err(|e| e.message())?;
            let dpi = GetDpiForWindow(window).max(96) as i32;
            let panel = Box::new(Self {
                window,
                dpi: Cell::new(dpi),
                fonts: RefCell::new(fonts(dpi)),
                back: CreateSolidBrush(BACK),
                field: CreateSolidBrush(FIELD),
                hot: Cell::default(),
                taskbar_created: RegisterWindowMessageW(w!("TaskbarCreated")),
                loaded: Settings::load(),
                wallpaper: RefCell::default(),
                preview: RefCell::default(),
                next_id: Cell::new(1),
                starting: Cell::default(),
                attempts: Cell::new(30),
                unattended: Cell::new(in_tray),
                tray_icon: icon(SM_CXSMICON, dpi as u32),
            });
            panel.create_controls();
            SetWindowLongPtrW(window, GWLP_USERDATA, &raw const *panel as isize);
            panel.set_icons();
            panel.layout();
            panel.add_tray_icon();

            let mut r = RECT {
                left: 0,
                top: 0,
                right: panel.px(500),
                bottom: panel.px(650),
            };
            let _ = AdjustWindowRectExForDpi(&mut r, style, false, WS_EX_CONTROLPARENT, dpi as u32);
            center(window, &mut r);
            let _ = SetWindowPos(
                window,
                None,
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            if in_tray {
                SetTimer(Some(window), START_IN_TRAY, 1500, None);
            } else {
                panel.restore();
            }
            Ok(panel)
        }
    }

    pub fn window(&self) -> HWND {
        self.window
    }

    /// A length of the 96 dpi design on this screen.
    fn px(&self, length: i32) -> i32 {
        (length * self.dpi.get() + 48) / 96
    }

    fn item(&self, id: i32) -> HWND {
        unsafe { GetDlgItem(Some(self.window), id) }.unwrap_or_default()
    }

    fn send(&self, id: i32, message: u32, wparam: usize, lparam: isize) -> isize {
        unsafe { SendMessageW(self.item(id), message, Some(WPARAM(wparam)), Some(LPARAM(lparam))) }.0
    }

    fn enable(&self, id: i32, on: bool) {
        let item = self.item(id);
        unsafe {
            // Hidden focus would leave the keyboard without effect.
            if !on && GetFocus() == item {
                let _ = SetFocus(Some(self.item(if id == PREVIEW || id == APPLY {
                    HIDE
                } else {
                    PREVIEW
                })));
            }
            let _ = EnableWindow(item, on);
        }
    }

    fn status(&self, text: &str) {
        let _ = with_wide(text, |t| unsafe { SetWindowTextW(self.item(STATUS), t) });
    }

    // ---- Controls

    fn create_controls(&self) {
        let label = |id, text: &str| self.control(w!("STATIC"), text, SS_NOPREFIX, id);
        label(TITLE, "AXI   /   LIVE WALLPAPER");
        label(
            SUBTITLE,
            "Onda, Túnel, Deriva y Ciudad de datos · Direct3D 11 · entorno local",
        );
        let row = |i: i32, text: &str| label(LABELS + i, text);

        let look = &self.loaded.look;
        // Each label goes right before its control, which is how screen readers pair them.
        row(0, "Fondo");
        self.combo(BACKGROUND, &BACKGROUNDS, self.loaded.background as usize);
        row(1, "Cambio automático");
        self.combo(
            TURN,
            &TURNS.map(|t| t.0),
            TURNS.iter().position(|t| t.1 == self.loaded.turn).unwrap_or(0),
        );
        row(2, "Color de la onda");
        self.combo(MONTH, &COLORS, look.month as usize - 1);
        row(3, "Momento / ambiente");
        self.combo(MOMENT, &MOMENTS, look.environment);
        row(4, "Rendimiento");
        self.combo(
            RATE,
            &RATES,
            match look.fps {
                30 => 0,
                60 => 1,
                _ => 2,
            },
        );
        row(5, "Pantalla");
        self.combo(SCREEN, &SCREENS, self.loaded.all_screens as usize);
        row(6, "Partículas");
        self.check(PARTICLES, "Polvo de luz", look.particles);
        row(7, "Reloj");
        self.check(CLOCK, "Marcar la hora con las barras", self.loaded.clock);
        row(8, "Monitor");
        self.check(MONITOR, "Mostrar CPU, GPU y RAM", self.loaded.monitor);
        row(9, "Luces del PC");
        self.check(LIGHTS, "Llevar los colores a los LED", self.loaded.lights);
        row(10, "Rendimiento en juegos");
        self.check(AUTO_PAUSE, "Pausar en pantalla completa", self.loaded.auto_pause);
        row(11, "Inicio de Windows");
        self.check(
            STARTUP,
            "Abrir en la bandeja al iniciar sesión",
            settings::starts_with_windows(),
        );
        self.enable_options();
        for (id, text) in [
            (PREVIEW, "Vista previa"),
            (APPLY, "Aplicar al escritorio"),
            (STOP, "Detener"),
            (PAUSE, "Pausar animación"),
            (HIDE, "Ocultar panel"),
            (EXIT, "Salir"),
        ] {
            let button = self.control(w!("BUTTON"), text, WS_TABSTOP.0 | BS_OWNERDRAW as u32, id);
            unsafe {
                let _ = SetWindowSubclass(button, Some(button_procedure), 0, self as *const Self as usize);
            }
        }
        self.enable(STOP, false);
        self.enable(PAUSE, false);
        label(STATUS, READY);
    }

    fn background(&self) -> Background {
        match self.selected(BACKGROUND) {
            1 => Background::Tunnel,
            2 => Background::Drift,
            3 => Background::City,
            _ => Background::Wave,
        }
    }

    fn turn(&self) -> u32 {
        TURNS[self.selected(TURN).min(TURNS.len() - 1)].1
    }

    /// Only the options of the backgrounds that will show can change.
    fn enable_options(&self) {
        let background = self.background();
        let all = self.turn() > 0;
        let wave = all || background == Background::Wave;
        self.enable(MONTH, wave);
        self.enable(MOMENT, wave || background == Background::City);
        self.enable(PARTICLES, wave);
        self.enable(CLOCK, all || background == Background::Drift);

        let moments = match background {
            Background::City if !all => &MOMENTS[..CITY_MOMENTS],
            _ => &MOMENTS[..],
        };
        if self.send(MOMENT, CB_GETCOUNT, 0, 0) as usize != moments.len() {
            let selected = self.selected(MOMENT);
            self.send(MOMENT, CB_RESETCONTENT, 0, 0);
            for item in moments {
                with_wide(item, |t| self.send(MOMENT, CB_ADDSTRING, 0, t.0 as isize));
            }
            // What the city does not have becomes automatic.
            let selected = if selected < moments.len() { selected } else { 0 };
            self.send(MOMENT, CB_SETCURSEL, selected, 0);
        }
    }

    fn control(&self, class: PCWSTR, text: &str, style: u32, id: i32) -> HWND {
        with_wide(text, |text| unsafe {
            CreateWindowExW(
                WS_EX_LEFT,
                class,
                text,
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE(style),
                0,
                0,
                0,
                0,
                Some(self.window),
                Some(HMENU(id as usize as *mut _)),
                Some(instance()),
                None,
            )
        })
        .unwrap_or_default()
    }

    fn combo(&self, id: i32, items: &[&str], selected: usize) {
        let style = WS_TABSTOP.0 | WS_VSCROLL.0 | (CBS_DROPDOWNLIST | CBS_OWNERDRAWFIXED | CBS_HASSTRINGS) as u32;
        let combo = self.control(w!("COMBOBOX"), "", style, id);
        for item in items {
            with_wide(item, |t| self.send(id, CB_ADDSTRING, 0, t.0 as isize));
        }
        self.send(id, CB_SETCURSEL, selected, 0);
        unsafe {
            let _ = SetWindowSubclass(combo, Some(combo_procedure), 0, self as *const Self as usize);
        }
    }

    fn check(&self, id: i32, text: &str, on: bool) {
        self.control(w!("BUTTON"), text, WS_TABSTOP.0 | BS_AUTOCHECKBOX as u32, id);
        self.send(id, BM_SETCHECK, on as usize, 0);
    }

    fn checked(&self, id: i32) -> bool {
        self.send(id, BM_GETCHECK, 0, 0) == 1
    }

    fn selected(&self, id: i32) -> usize {
        self.send(id, CB_GETCURSEL, 0, 0).max(0) as usize
    }

    /// Places everything for the current dpi.
    fn layout(&self) {
        let fonts = self.fonts.borrow();
        let set_font = |id, font: HFONT| self.send(id, WM_SETFONT, font.0 as usize, 1);
        let place = |id, x, y, w, h| unsafe {
            let _ = SetWindowPos(self.item(id), None, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
        };
        let px = |v| self.px(v);
        let line = fonts.line;
        // The labels of 0.2 left a sixth of the text height before the text.
        let pad = (line + 5) / 6;

        set_font(TITLE, fonts.title);
        place(TITLE, px(24) + px(5), px(18), px(440), px(38));
        set_font(SUBTITLE, fonts.text);
        place(SUBTITLE, px(25) + pad, px(57), px(440), line);
        for i in 0..ROWS {
            let top = px(96 + 30 * i);
            let height = if i == ROWS - 1 { px(35) } else { px(30) };
            set_font(LABELS + i, fonts.text);
            place(LABELS + i, px(27) + pad, top + (height - line) / 2, px(172), line);
            let id = BACKGROUND + i;
            if i < LISTS {
                set_font(id, fonts.list);
                let line = fonts.list_line;
                self.send(id, CB_SETITEMHEIGHT, usize::MAX, (line + px(2)) as isize);
                self.send(id, CB_SETITEMHEIGHT, 0, line as isize);
                // The height includes the open list.
                place(id, px(205), top + px(3), px(268), line * 14 + px(12));
            } else {
                set_font(id, fonts.text);
                place(id, px(205), top + px(3), px(268), line + px(4));
            }
        }
        for (id, x, y, w) in [
            (PREVIEW, 24, 479, 140),
            (APPLY, 174, 479, 190),
            (STOP, 374, 479, 102),
            (PAUSE, 24, 527, 180),
            (HIDE, 215, 527, 150),
            (EXIT, 374, 527, 102),
        ] {
            set_font(id, fonts.text);
            place(id, px(x), px(y), px(w), px(36));
        }
        set_font(STATUS, fonts.text);
        place(STATUS, px(24) + pad, px(582), px(450) - pad, px(56));
        let _ = unsafe { InvalidateRect(Some(self.window), None, true) };
    }

    fn set_icons(&self) {
        let dpi = self.dpi.get() as u32;
        for (kind, metric) in [(ICON_BIG, SM_CXICON), (ICON_SMALL, SM_CXSMICON)] {
            unsafe {
                SendMessageW(
                    self.window,
                    WM_SETICON,
                    Some(WPARAM(kind as usize)),
                    Some(LPARAM(icon(metric, dpi).0 as isize)),
                )
            };
        }
    }

    // ---- Drawing

    fn draw_button(&self, d: &DRAWITEMSTRUCT) {
        let tones = if d.CtlID as i32 == APPLY { &ACCENT } else { &PLAIN };
        let has = |flag: ODS_FLAGS| d.itemState.0 & flag.0 != 0;
        let face = match () {
            _ if has(ODS_SELECTED) => tones[2],
            _ if self.hot.get() == d.hwndItem => tones[1],
            _ => tones[0],
        };
        let mut r = d.rcItem;
        unsafe {
            fill(d.hDC, &r, face);
            frame(d.hDC, &r, WHITE);
            if has(ODS_FOCUS) {
                let _ = InflateRect(&mut r, -1, -1);
                frame(d.hDC, &r, WHITE);
                if !has(ODS_NOFOCUSRECT) {
                    let _ = InflateRect(&mut r, -3, -3);
                    frame(d.hDC, &r, tones[2]);
                }
            }
            SetTextColor(d.hDC, if has(ODS_DISABLED) { tones[3] } else { WHITE });
            // 0.2 rounded the centre to the left.
            let middle = RECT {
                right: d.rcItem.right - 1,
                ..d.rcItem
            };
            draw_text(d.hDC, d.hwndItem, self.fonts.borrow().text, middle, DT_CENTER);
        }
    }

    fn draw_combo_item(&self, d: &DRAWITEMSTRUCT) {
        if d.itemID == u32::MAX {
            return;
        }
        let mut text = [0u16; 128];
        let selected = d.itemState.0 & ODS_SELECTED.0 != 0;
        unsafe {
            let length = SendMessageW(
                d.hwndItem,
                CB_GETLBTEXT,
                Some(WPARAM(d.itemID as usize)),
                Some(LPARAM(text.as_mut_ptr() as isize)),
            )
            .0;
            let color = |index| COLORREF(GetSysColor(index));
            fill(d.hDC, &d.rcItem, if selected { color(COLOR_HIGHLIGHT) } else { FIELD });
            let ink = match () {
                _ if d.itemState.0 & ODS_DISABLED.0 != 0 => FADED,
                _ if selected => color(COLOR_HIGHLIGHTTEXT),
                _ => WHITE,
            };
            SetTextColor(d.hDC, ink);
            SetBkMode(d.hDC, TRANSPARENT);
            let mut r = d.rcItem;
            r.left += self.px(1);
            let length = (length.max(0) as usize).min(text.len());
            DrawTextW(
                d.hDC,
                &mut text[..length],
                &mut r,
                DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
            );
            if d.itemState.0 & ODS_FOCUS.0 != 0 && d.itemState.0 & ODS_NOFOCUSRECT.0 == 0 {
                SetTextColor(d.hDC, WHITE);
                SetBkColor(d.hDC, FIELD);
                let _ = DrawFocusRect(d.hDC, &d.rcItem);
            }
        }
    }

    /// The flat border and arrow of the lists.
    fn draw_combo_frame(&self, combo: HWND) {
        unsafe {
            let dc = GetDC(Some(combo));
            let mut r = RECT::default();
            let _ = GetClientRect(combo, &mut r);
            let button = GetSystemMetricsForDpi(SM_CXHSCROLL, self.dpi.get() as u32);
            let mut inner = RECT {
                left: 1,
                top: 1,
                right: r.right - button - 1,
                bottom: r.bottom - 1,
            };
            let arrow = RECT {
                left: inner.right,
                top: 1,
                right: r.right - 1,
                bottom: r.bottom - 1,
            };
            fill(dc, &arrow, COLORREF(GetSysColor(COLOR_BTNFACE)));
            frame(dc, &r, WHITE);
            fill(
                dc,
                &RECT {
                    right: arrow.left + 1,
                    ..arrow
                },
                WHITE,
            );
            frame(dc, &inner, FIELD);
            let _ = InflateRect(&mut inner, -1, -1);
            frame(dc, &inner, FIELD);

            let size = self.px(2);
            let x = (arrow.left + arrow.right) / 2 + (arrow.right - arrow.left) % 2;
            let y = (arrow.top + arrow.bottom) / 2;
            let ink = COLORREF(GetSysColor(COLOR_BTNTEXT));
            for i in 0..=size {
                fill(
                    dc,
                    &RECT {
                        left: x - size + i,
                        top: y - 1 + i,
                        right: x + size + 1 - i,
                        bottom: y + i,
                    },
                    ink,
                );
            }
            ReleaseDC(Some(combo), dc);
        }
    }

    fn draw_check(&self, d: &NMCUSTOMDRAW) {
        let check = d.hdr.hwndFrom;
        unsafe {
            let theme = OpenThemeDataForDpi(Some(check), w!("BUTTON"), self.dpi.get() as u32);
            let state = d.uItemState.0;
            let enabled = state & CDIS_DISABLED.0 == 0;
            let mut look = if !enabled {
                4
            } else if state & CDIS_SELECTED.0 != 0 {
                3
            } else if state & CDIS_HOT.0 != 0 {
                2
            } else {
                1
            };
            let on = SendMessageW(check, BM_GETCHECK, None, None).0 == 1;
            if on {
                look += 4;
            }
            let mut r = d.rc;
            fill(d.hdc, &r, BACK);
            let mut size = SIZE {
                cx: self.px(13),
                cy: self.px(13),
            };
            if !theme.is_invalid()
                && let Ok(real) = GetThemePartSize(theme, Some(d.hdc), BP_CHECKBOX.0, look, None, TS_DRAW)
            {
                size = real;
            }
            let top = (r.top + r.bottom - size.cy) / 2;
            let mut glyph = RECT {
                left: r.left,
                top,
                right: r.left + size.cx,
                bottom: top + size.cy,
            };
            if theme.is_invalid() {
                let state = DFCS_BUTTONCHECK.0 | if on { DFCS_CHECKED.0 } else { 0 };
                let _ = DrawFrameControl(d.hdc, &mut glyph, DFC_BUTTON, DFCS_STATE(state));
            } else {
                let _ = DrawThemeBackground(theme, d.hdc, BP_CHECKBOX.0, look, &glyph, None);
                let _ = CloseThemeData(theme);
            }
            let fonts = self.fonts.borrow();
            r.left = glyph.right + self.px(3) + (fonts.line + 5) / 6;
            r.bottom -= self.px(2);
            SetTextColor(d.hdc, if enabled { WHITE } else { FADED });
            let used = draw_text(d.hdc, check, fonts.text, r, DT_LEFT);
            let cues = SendMessageW(check, WM_QUERYUISTATE, None, None).0 as u32;
            if state & CDIS_FOCUS.0 != 0 && cues & UISF_HIDEFOCUS == 0 {
                let mut around = used;
                let _ = InflateRect(&mut around, self.px(2), 1);
                SetBkColor(d.hdc, BACK);
                let _ = DrawFocusRect(d.hdc, &around);
            }
        }
    }

    // ---- Tray

    fn tray(&self) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.window,
            uID: 1,
            ..Default::default()
        }
    }

    fn add_tray_icon(&self) {
        let mut data = self.tray();
        data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        data.uCallbackMessage = WM_TRAY;
        data.hIcon = self.tray_icon;
        copy(&mut data.szTip, APP);
        let _ = unsafe { Shell_NotifyIconW(NIM_ADD, &data) };
    }

    fn balloon(&self, text: &str) {
        let mut data = self.tray();
        data.uFlags = NIF_INFO;
        data.dwInfoFlags = NIIF_WARNING;
        copy(&mut data.szInfoTitle, APP);
        copy(&mut data.szInfo, text);
        let _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) };
    }

    fn tray_menu(&self) {
        unsafe {
            let Ok(menu) = CreatePopupMenu() else {
                return;
            };
            for (id, text) in [
                (SHOW, w!("Mostrar controles")),
                (PAUSE, w!("Pausar / reanudar")),
                (STOP, w!("Detener fondo")),
                (EXIT, w!("Salir")),
            ] {
                let _ = AppendMenuW(menu, MF_STRING, id as usize, text);
            }
            let mut at = POINT::default();
            let _ = GetCursorPos(&mut at);
            // Without this the menu stays open after clicking elsewhere.
            let _ = SetForegroundWindow(self.window);
            let chosen = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON,
                at.x,
                at.y,
                None,
                self.window,
                None,
            );
            let _ = DestroyMenu(menu);
            self.command(chosen.0);
        }
    }

    fn hide(&self) {
        self.close(&self.preview);
        let _ = unsafe { ShowWindow(self.window, SW_HIDE) };
    }

    fn restore(&self) {
        unsafe {
            let _ = ShowWindow(self.window, SW_SHOW);
            let _ = ShowWindow(self.window, SW_RESTORE);
            let _ = SetForegroundWindow(self.window);
            if GetFocus() == self.window || GetFocus().is_invalid() {
                let _ = SetFocus(Some(self.item(BACKGROUND)));
            }
        }
    }

    // ---- The background

    fn settings(&self, apply_on_login: bool) -> Settings {
        Settings {
            background: self.background(),
            turn: self.turn(),
            clock: self.checked(CLOCK),
            monitor: self.checked(MONITOR),
            lights: self.checked(LIGHTS),
            look: Look {
                month: self.selected(MONTH) as u32 + 1,
                environment: self.selected(MOMENT).min(ENVIRONMENTS.len() - 1),
                particles: self.checked(PARTICLES),
                fps: [30, 60, 0][self.selected(RATE).min(2)],
            },
            all_screens: self.selected(SCREEN) == 1,
            auto_pause: self.checked(AUTO_PAUSE),
            apply_on_login,
        }
    }

    /// Ends a wave. Nothing stays borrowed meanwhile, because its windows send messages.
    fn close(&self, slot: &RefCell<Option<Box<Wallpaper>>>) {
        let wave = slot.take();
        if let Some(wave) = &wave
            && self.starting.get() == Some(wave.id)
        {
            self.set_starting(None);
        }
        drop(wave);
        self.update_buttons();
    }

    /// Armoury Crate leaves the lights alone while the wallpaper on the desktop uses them.
    fn settle_lights(&self) {
        aura::hold(self.wallpaper.borrow().as_ref().is_some_and(|w| w.lights()));
    }

    fn set_starting(&self, id: Option<usize>) {
        self.starting.set(id);
        self.enable(PREVIEW, id.is_none());
        self.enable(APPLY, id.is_none());
    }

    fn update_buttons(&self) {
        let wallpaper = self.wallpaper.borrow();
        let paused = wallpaper.as_ref().is_some_and(|w| w.paused);
        let ready = |w: &Option<Box<Wallpaper>>| w.as_ref().is_some_and(|w| self.starting.get() != Some(w.id));
        self.enable(PAUSE, ready(&wallpaper));
        self.enable(STOP, ready(&wallpaper) || ready(&self.preview.borrow()));
        let text = if paused {
            w!("Reanudar animación")
        } else {
            w!("Pausar animación")
        };
        let _ = unsafe { SetWindowTextW(self.item(PAUSE), text) };
        unsafe {
            if wallpaper.is_some() {
                SetTimer(Some(self.window), WATCH, 1000, None);
            } else {
                let _ = KillTimer(Some(self.window), WATCH);
            }
        }
    }

    fn start(&self, on_desktop: bool) {
        if self.starting.get().is_some() {
            return;
        }
        let slot = if on_desktop {
            self.close(&self.preview);
            &self.wallpaper
        } else {
            &self.preview
        };
        self.close(slot);
        self.status("Iniciando Direct3D 11...");
        let id = self.next_id.replace(self.next_id.get() + 1);
        self.set_starting(Some(id));
        let create = if on_desktop {
            Wallpaper::on_desktop
        } else {
            Wallpaper::preview
        };
        match create(self.window, id, self.settings(true)) {
            Ok(wave) => {
                slot.replace(Some(wave));
            }
            Err(reason) => self.not_started(&reason),
        }
        self.settle_lights();
    }

    fn not_started(&self, reason: &str) {
        self.set_starting(None);
        self.update_buttons();
        let text = format!("No activado: {reason}");
        self.status(&text);
        if self.unattended.replace(false) {
            self.balloon(&text);
        }
    }

    /// A wave drew its first frame, or stopped by itself.
    fn player_message(&self, id: usize, ready: bool) {
        let is = |slot: &RefCell<Option<Box<Wallpaper>>>| slot.borrow().as_ref().is_some_and(|w| w.id == id);
        let on_desktop = is(&self.wallpaper);
        if !on_desktop && !is(&self.preview) {
            return; // It was already closed.
        }
        let slot = if on_desktop { &self.wallpaper } else { &self.preview };
        if ready {
            self.set_starting(None);
            self.update_buttons();
            self.unattended.set(false);
            if !on_desktop {
                self.status(if self.turn() > 0 {
                    "Vista previa activa · aquí cambia cada 10 segundos para que lo veas."
                } else {
                    "Vista previa activa (el fondo del escritorio no cambia)."
                });
                return;
            }
            self.status(ACTIVE);
            if let Err(e) = self.settings(true).save() {
                self.status(&format!("Fondo activo; no se guardaron ajustes: {e}"));
            }
        } else {
            let reason = slot.borrow().as_ref().map(|w| w.error()).unwrap_or_default();
            let starting = self.starting.get() == Some(id);
            self.close(slot);
            self.settle_lights();
            if starting {
                self.not_started(&reason);
            } else {
                self.status(&reason);
            }
        }
    }

    /// Stops everything. When the user asks for it, it also stays off next time.
    fn stop(&self, remember: bool) {
        self.close(&self.preview);
        self.close(&self.wallpaper);
        self.settle_lights();
        if remember {
            self.cancel_startup();
            self.status("Detenido · el fondo original se mantiene.");
            if let Err(e) = self.settings(false).save() {
                self.status(&format!("Detenido; no se guardaron ajustes: {e}"));
            }
        }
    }

    fn toggle_pause(&self) {
        let paused = match &mut *self.wallpaper.borrow_mut() {
            Some(wave) if self.starting.get() != Some(wave.id) => {
                wave.paused = !wave.paused;
                wave.update_pause();
                wave.paused
            }
            _ => return,
        };
        self.update_buttons();
        self.status(if paused {
            "Pausado"
        } else {
            "Activo · pausa automática según los ajustes"
        });
    }

    fn watch(&self) {
        let result = match &mut *self.wallpaper.borrow_mut() {
            Some(wave) => wave.watch(),
            None => Ok(()),
        };
        if let Err(reason) = result {
            self.close(&self.wallpaper);
            self.settle_lights();
            self.status(&reason);
        }
    }

    fn cancel_startup(&self) {
        unsafe {
            let _ = KillTimer(Some(self.window), START_IN_TRAY);
            let _ = KillTimer(Some(self.window), FIND_LAYER);
        }
    }

    /// After signing in, Explorer may take a while to create the layer of the wallpaper.
    fn start_in_tray(&self) {
        self.cancel_startup();
        if !self.loaded.apply_on_login || self.wallpaper.borrow().is_some() || self.starting.get().is_some() {
            return;
        }
        match desktop::probe() {
            Ok(_) => self.start(true),
            Err(_) if self.attempts.get() > 1 => {
                self.attempts.set(self.attempts.get() - 1);
                unsafe { SetTimer(Some(self.window), FIND_LAYER, 2000, None) };
            }
            Err(reason) => {
                let text = format!("Explorer aún no ofrece capa de fondo: {reason}");
                self.status(&text);
                self.balloon(&text);
            }
        }
    }

    // ---- Messages

    fn command(&self, id: i32) {
        match id {
            SHOW => self.restore(),
            PREVIEW => self.start(false),
            APPLY => self.start(true),
            STOP => self.stop(true),
            PAUSE => self.toggle_pause(),
            HIDE => self.hide(),
            EXIT => unsafe {
                let _ = DestroyWindow(self.window);
            },
            STARTUP => {
                let on = self.checked(STARTUP);
                match settings::set_starts_with_windows(on) {
                    Ok(()) => self.status(if on {
                        "Inicio automático activado."
                    } else {
                        "Inicio automático desactivado."
                    }),
                    Err(reason) => {
                        self.send(STARTUP, BM_SETCHECK, settings::starts_with_windows() as usize, 0);
                        self.status(&reason);
                    }
                }
            }
            _ => {}
        }
    }

    fn message(&self, message: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
        let done = Some(LRESULT(0));
        match message {
            WM_COMMAND => {
                let id = (wparam.0 & 0xffff) as i32;
                let click = wparam.0 >> 16 == BN_CLICKED as usize;
                // Enter presses the button with the focus.
                let focus = unsafe { GetFocus() };
                let focused = unsafe { GetDlgCtrlID(focus) };
                if (id == BACKGROUND || id == TURN) && wparam.0 >> 16 == CBN_SELCHANGE as usize {
                    self.enable_options();
                } else if id == IDOK.0 && (PREVIEW..=EXIT).contains(&focused) {
                    self.command(focused);
                } else if click && lparam.0 != 0 {
                    self.command(id);
                }
                return done;
            }
            WM_DRAWITEM => {
                let d = unsafe { &*(lparam.0 as *const DRAWITEMSTRUCT) };
                if d.CtlType == ODT_BUTTON {
                    self.draw_button(d);
                } else {
                    self.draw_combo_item(d);
                }
                return Some(LRESULT(1));
            }
            WM_NOTIFY => {
                let header = unsafe { &*(lparam.0 as *const NMHDR) };
                if header.code == NM_CUSTOMDRAW && (PARTICLES..=STARTUP).contains(&(header.idFrom as i32)) {
                    let d = unsafe { &*(lparam.0 as *const NMCUSTOMDRAW) };
                    if d.dwDrawStage == CDDS_PREPAINT {
                        self.draw_check(d);
                        return Some(LRESULT(CDRF_SKIPDEFAULT as isize));
                    }
                }
            }
            WM_CTLCOLORSTATIC | WM_CTLCOLORBTN | WM_CTLCOLORLISTBOX => {
                let dc = HDC(wparam.0 as *mut _);
                let id = unsafe { GetDlgCtrlID(HWND(lparam.0 as *mut _)) };
                let (back, brush) = if message == WM_CTLCOLORLISTBOX {
                    (FIELD, self.field)
                } else {
                    (BACK, self.back)
                };
                unsafe {
                    SetTextColor(dc, if id == STATUS || id == SUBTITLE { SOFT } else { WHITE });
                    SetBkColor(dc, back);
                }
                return Some(LRESULT(brush.0 as isize));
            }
            WM_ERASEBKGND => unsafe {
                let mut r = RECT::default();
                let _ = GetClientRect(self.window, &mut r);
                FillRect(HDC(wparam.0 as *mut _), &r, self.back);
                return Some(LRESULT(1));
            },
            WM_GETMINMAXINFO => {
                let info = unsafe { &mut *(lparam.0 as *mut MINMAXINFO) };
                info.ptMinTrackSize = POINT {
                    x: self.px(516),
                    y: self.px(685),
                };
                return done;
            }
            WM_DPICHANGED => {
                let r = unsafe { &*(lparam.0 as *const RECT) };
                self.dpi.set((wparam.0 & 0xffff) as i32);
                let old = self.fonts.replace(fonts(self.dpi.get()));
                self.set_icons();
                self.layout();
                old.free();
                unsafe {
                    let _ = SetWindowPos(
                        self.window,
                        None,
                        r.left,
                        r.top,
                        r.right - r.left,
                        r.bottom - r.top,
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                }
                return done;
            }
            WM_SIZE if wparam.0 as u32 == SIZE_MINIMIZED => self.hide(),
            // Closing the window keeps the wallpaper. Only "Salir" ends the program.
            WM_CLOSE => {
                self.hide();
                return done;
            }
            WM_ACTIVATE if wparam.0 & 0xffff != 0 => {
                if unsafe { GetFocus() }.is_invalid() {
                    unsafe {
                        let _ = SetFocus(Some(self.item(BACKGROUND)));
                    }
                }
            }
            WM_DISPLAYCHANGE => {
                for slot in [&self.wallpaper, &self.preview] {
                    if let Some(wave) = &*slot.borrow() {
                        wave.display_changed();
                    }
                }
            }
            WM_TIMER => {
                match wparam.0 {
                    START_IN_TRAY | FIND_LAYER => self.start_in_tray(),
                    WATCH => self.watch(),
                    _ => {}
                }
                return done;
            }
            WM_PLAYER => {
                self.player_message(wparam.0, lparam.0 == 1);
                return done;
            }
            WM_PREVIEW_CLOSED => {
                if self.preview.borrow().as_ref().is_some_and(|w| w.id == wparam.0) {
                    self.close(&self.preview);
                    self.status(if self.wallpaper.borrow().is_some() {
                        ACTIVE
                    } else {
                        READY
                    });
                }
                return done;
            }
            WM_TRAY => {
                match lparam.0 as u32 {
                    WM_LBUTTONDBLCLK => self.restore(),
                    WM_RBUTTONUP => self.tray_menu(),
                    _ => {}
                }
                return done;
            }
            WM_DESTROY => {
                self.stop(false);
                unsafe {
                    let _ = Shell_NotifyIconW(NIM_DELETE, &self.tray());
                    PostQuitMessage(0);
                }
                return done;
            }
            m if m == self.taskbar_created => self.add_tray_icon(),
            _ => {}
        }
        None
    }
}

unsafe extern "system" fn procedure(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        let panel = (GetWindowLongPtrW(window, GWLP_USERDATA) as *const Panel).as_ref();
        if let Some(result) = panel.and_then(|p| p.message(message, wparam, lparam)) {
            return result;
        }
        DefWindowProcW(window, message, wparam, lparam)
    }
}

/// Lights the button under the mouse.
unsafe extern "system" fn button_procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _: usize,
    panel: usize,
) -> LRESULT {
    unsafe {
        let panel = &*(panel as *const Panel);
        match message {
            WM_MOUSEMOVE if panel.hot.get() != window => {
                panel.hot.set(window);
                let _ = InvalidateRect(Some(window), None, false);
                let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: window,
                    dwHoverTime: 0,
                });
            }
            WM_MOUSELEAVE => {
                panel.hot.set(HWND::default());
                let _ = InvalidateRect(Some(window), None, false);
            }
            WM_ERASEBKGND => return LRESULT(1),
            _ => {}
        }
        DefSubclassProc(window, message, wparam, lparam)
    }
}

unsafe extern "system" fn combo_procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _: usize,
    panel: usize,
) -> LRESULT {
    let result = unsafe { DefSubclassProc(window, message, wparam, lparam) };
    if message == WM_PAINT {
        unsafe { &*(panel as *const Panel) }.draw_combo_frame(window);
    }
    result
}

// ---- Helpers

impl Fonts {
    fn free(self) {
        unsafe {
            let _ = DeleteObject(self.text.into());
            let _ = DeleteObject(self.title.into());
            let _ = DeleteObject(self.list.into());
        }
    }
}

fn fonts(dpi: i32) -> Fonts {
    let font = |height: i32, weight: FONT_WEIGHT| unsafe {
        CreateFontW(
            -height,
            0,
            0,
            0,
            weight.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            DEFAULT_QUALITY,
            0,
            w!("Segoe UI"),
        )
    };
    let line = |font: HFONT| unsafe {
        let mut metrics = TEXTMETRICW::default();
        let dc = GetDC(None);
        let old = SelectObject(dc, font.into());
        let _ = GetTextMetricsW(dc, &mut metrics);
        SelectObject(dc, old);
        ReleaseDC(None, dc);
        metrics.tmHeight
    };
    // 10 and 18 points.
    let text = font((10 * dpi + 71) / 72, FW_NORMAL);
    let list = font(10 * dpi / 72, FW_NORMAL);
    let title = font((18 * dpi + 71) / 72, FW_BOLD);
    Fonts {
        text,
        title,
        list,
        line: line(text),
        list_line: line(list),
    }
}

/// The program's icon at the size `metric` has for this dpi.
pub(crate) fn icon(metric: SYSTEM_METRICS_INDEX, dpi: u32) -> HICON {
    unsafe {
        let size = GetSystemMetricsForDpi(metric, dpi);
        LoadImageW(
            Some(instance()),
            PCWSTR(std::ptr::without_provenance(1)),
            IMAGE_ICON,
            size,
            size,
            LR_SHARED,
        )
        .map(|h| HICON(h.0))
        .unwrap_or_default()
    }
}

/// Moves `r` to the middle of the screen of `window`, without covering the taskbar.
pub(crate) fn center(window: HWND, r: &mut RECT) {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    unsafe {
        let _ = GetMonitorInfoW(MonitorFromWindow(window, MONITOR_DEFAULTTOPRIMARY), &mut info);
        let area = info.rcWork;
        let x = area.left + ((area.right - area.left) - (r.right - r.left)) / 2;
        let y = area.top + ((area.bottom - area.top) - (r.bottom - r.top)) / 2;
        let _ = OffsetRect(r, x.max(area.left) - r.left, y.max(area.top) - r.top);
    }
}

fn copy(to: &mut [u16], text: &str) {
    let room = to.len() - 1;
    for (slot, unit) in to[..room].iter_mut().zip(text.encode_utf16()) {
        *slot = unit;
    }
}

unsafe fn fill(dc: HDC, r: &RECT, color: COLORREF) {
    unsafe {
        SetDCBrushColor(dc, color);
        FillRect(dc, r, HBRUSH(GetStockObject(DC_BRUSH).0));
    }
}

unsafe fn frame(dc: HDC, r: &RECT, color: COLORREF) {
    unsafe {
        SetDCBrushColor(dc, color);
        FrameRect(dc, r, HBRUSH(GetStockObject(DC_BRUSH).0));
    }
}

/// Draws the text of `window` in one line and returns where it went.
unsafe fn draw_text(dc: HDC, window: HWND, font: HFONT, r: RECT, align: DRAW_TEXT_FORMAT) -> RECT {
    unsafe {
        let mut text = [0u16; 128];
        let length = GetWindowTextW(window, &mut text) as usize;
        let old = SelectObject(dc, font.into());
        SetBkMode(dc, TRANSPARENT);
        let flags = align | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX;
        let mut used = RECT {
            right: r.left,
            bottom: r.top,
            ..r
        };
        DrawTextW(dc, &mut text[..length], &mut used, flags | DT_CALCRECT);
        let mut all = r;
        DrawTextW(dc, &mut text[..length], &mut all, flags);
        SelectObject(dc, old);
        let top = (r.top + r.bottom - (used.bottom - used.top)) / 2;
        RECT {
            left: r.left,
            top,
            right: used.right,
            bottom: top + used.bottom - used.top,
        }
    }
}
