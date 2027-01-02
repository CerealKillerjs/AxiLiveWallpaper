//! Keeps Armoury Crate from writing its own colours while AXI has the lights, with the calls that
//! ASUS documents for it: SwitchMode takes the control and ReleaseControl gives it back.
//!
//! Giving it back takes some 15 seconds, and the library of ASUS prints and starts things of its
//! own. So another copy of this program does it, and AXI can close at once. That copy also gives
//! the control back if AXI ends in any other way, because then its input closes.

use std::{
    io::{Read, Write},
    os::windows::process::CommandExt,
    process::{Child, Command, Stdio},
    sync::{
        Mutex,
        atomic::{AtomicU32, Ordering::Relaxed},
        mpsc::{RecvTimeoutError, channel},
    },
    time::{Duration, Instant},
};

use windows::{
    Win32::{
        Foundation::{CloseHandle, E_FAIL},
        System::{Com::*, Threading::*, Variant::VARIANT},
    },
    core::{GUID, PCWSTR, Result, w},
};

/// The argument that makes the program only keep the control.
pub const ARGUMENT: &str = "--hold-aura";
const SDK: PCWSTR = w!("aura.sdk.1");

static KEEPER: Mutex<Option<Child>> = Mutex::new(None);
/// Goes up when Armoury Crate has just let go, which may leave the lights in another mode.
static TAKEN: AtomicU32 = AtomicU32::new(0);

pub(super) fn taken() -> u32 {
    TAKEN.load(Relaxed)
}

/// Takes the control, or gives it back. Saying the same again changes nothing.
pub fn hold(on: bool) {
    let mut keeper = KEEPER.lock().unwrap();
    if !on {
        // Its input closes here, and it ends by itself.
        *keeper = None;
        return;
    }
    let alive = keeper.as_mut().is_some_and(|k| matches!(k.try_wait(), Ok(None)));
    if !alive {
        *keeper = start();
    }
}

fn start() -> Option<Child> {
    // Most computers do not have it.
    unsafe { CLSIDFromProgID(SDK) }.ok()?;
    let mut child = Command::new(std::env::current_exe().ok()?)
        .arg(ARGUMENT)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW.0)
        .spawn()
        .ok()?;
    let mut output = child.stdout.take()?;
    // Reads to the end, so what the library prints never fills the pipe.
    let _ = std::thread::Builder::new().name("aura".into()).spawn(move || {
        let mut buffer = [0; 256];
        while let Ok(n @ 1..) = output.read(&mut buffer) {
            if buffer[..n].contains(&READY) {
                TAKEN.fetch_add(1, Relaxed);
            }
        }
    });
    Some(child)
}

/// A byte that no text has.
const READY: u8 = 1;

/// The control is asked for again from time to time, because the service of ASUS forgets it when it
/// starts, which can be after AXI. It takes some milliseconds and writes nothing to the lights.
const OFTEN: Duration = Duration::from_secs(15);
const SELDOM: Duration = Duration::from_secs(300);
/// How long after the start it asks often.
const STARTING: Duration = Duration::from_secs(180);

/// What the other copy does until its input closes.
pub fn keep() -> Result<()> {
    unsafe {
        // The one before may still be giving the control back, and that would take it from this.
        let turn = CreateMutexW(None, false, w!(r"Local\AxiLiveWallpaper.Aura"))?;
        WaitForSingleObject(turn, INFINITE);
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let (open, closed) = channel::<()>();
        std::thread::spawn(move || {
            let _ = std::io::stdin().read_to_end(&mut Vec::new());
            drop(open);
        });
        let started = Instant::now();
        let mut held: Option<IDispatch> = None;
        loop {
            let had = held.is_some();
            held = held.or_else(|| connect().ok());
            held = held.filter(|sdk| call(sdk, w!("SwitchMode"), &mut []).is_ok());
            if held.is_some() && !had {
                let mut output = std::io::stdout();
                let _ = output.write_all(&[READY]);
                let _ = output.flush();
            }
            let often = held.is_none() || started.elapsed() < STARTING;
            if closed.recv_timeout(if often { OFTEN } else { SELDOM }) != Err(RecvTimeoutError::Timeout) {
                break;
            }
        }
        let given = held.map_or(Ok(()), |sdk| {
            call(&sdk, w!("ReleaseControl"), &mut [VARIANT::from(0i32)])
        });
        let _ = ReleaseMutex(turn);
        let _ = CloseHandle(turn);
        given
    }
}

fn connect() -> Result<IDispatch> {
    unsafe { CoCreateInstance(&CLSIDFromProgID(SDK)?, None, CLSCTX_INPROC_SERVER) }
}

fn call(object: &IDispatch, name: PCWSTR, arguments: &mut [VARIANT]) -> Result<()> {
    let mut id = 0;
    let parameters = DISPPARAMS {
        rgvarg: arguments.as_mut_ptr(),
        cArgs: arguments.len() as u32,
        ..Default::default()
    };
    unsafe {
        object.GetIDsOfNames(&GUID::zeroed(), &name, 1, 0, &mut id)?;
        if id == -1 {
            return Err(E_FAIL.into());
        }
        object.Invoke(id, &GUID::zeroed(), 0, DISPATCH_METHOD, &parameters, None, None, None)
    }
}
