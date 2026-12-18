//! libmpv の必要最小限の C API を `libloading` で動的に呼ぶ。
use libloading::Library;
use std::ffi::{c_char, c_double, c_int, c_void, CStr, CString};
use std::path::PathBuf;

const MPV_FORMAT_NONE: c_int = 0;
const MPV_FORMAT_FLAG: c_int = 3;
const MPV_FORMAT_DOUBLE: c_int = 5;

const EV_NONE: c_int = 0;
const EV_SHUTDOWN: c_int = 1;
const EV_END_FILE: c_int = 7;
const EV_FILE_LOADED: c_int = 8;
const EV_PROPERTY_CHANGE: c_int = 22;

#[repr(C)]
struct RawEvent {
    event_id: c_int,
    error: c_int,
    reply_userdata: u64,
    data: *mut c_void,
}

#[repr(C)]
struct RawProperty {
    name: *const c_char,
    format: c_int,
    data: *mut c_void,
}

#[repr(C)]
struct RawEndFile {
    reason: c_int,
    error: c_int,
}

pub enum MpvEvent {
    None,
    Shutdown,
    FileLoaded,
    Position(f64),
    Duration(f64),
    Paused(bool),
    EndEof,
    EndError(String),
    Other,
}

type FnCreate = unsafe extern "C" fn() -> *mut c_void;
type FnInit = unsafe extern "C" fn(*mut c_void) -> c_int;
type FnDestroy = unsafe extern "C" fn(*mut c_void);
type FnSetStr = unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char) -> c_int;
type FnCommand = unsafe extern "C" fn(*mut c_void, *mut *const c_char) -> c_int;
type FnWait = unsafe extern "C" fn(*mut c_void, c_double) -> *mut RawEvent;
type FnObserve = unsafe extern "C" fn(*mut c_void, u64, *const c_char, c_int) -> c_int;
type FnErr = unsafe extern "C" fn(c_int) -> *const c_char;
type FnGetStr = unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_char;
type FnFree = unsafe extern "C" fn(*mut c_void);

pub struct Mpv {
    handle: *mut c_void,
    destroy: FnDestroy,
    set_option_string: FnSetStr,
    set_property_string: FnSetStr,
    command: FnCommand,
    wait_event: FnWait,
    error_string: FnErr,
    get_property_string: FnGetStr,
    free: FnFree,
    // Library は最後に drop される (フィールド順)
    _lib: Library,
}

// ハンドルは mpv スレッド内でのみ使う。生成したスレッドに move するため Send は必要。
unsafe impl Send for Mpv {}

fn find_dll() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Ok(p) = std::env::var("KP_LIBMPV") {
        v.push(PathBuf::from(p));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            v.push(dir.join("libmpv-2.dll"));
            // 開発時: target/<profile>[/deps] から リポジトリ直下の vendor/mpv
            for up in dir.ancestors().take(9) {
                v.push(up.join("vendor").join("mpv").join("libmpv-2.dll"));
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        v.push(cwd.join("vendor").join("mpv").join("libmpv-2.dll"));
    }
    v.push(PathBuf::from("libmpv-2.dll"));
    v
}

impl Mpv {
    pub fn new(extra: &[(String, String)]) -> Result<Mpv, String> {
        let mut last_err = String::from("libmpv-2.dll が見つかりません");
        let mut lib = None;
        for p in find_dll() {
            if p.is_absolute() && !p.exists() {
                continue;
            }
            match unsafe { Library::new(&p) } {
                Ok(l) => {
                    lib = Some(l);
                    break;
                }
                Err(e) => last_err = format!("{}: {e}", p.display()),
            }
        }
        let lib = lib.ok_or(last_err)?;
        unsafe {
            macro_rules! sym {
                ($n:literal, $t:ty) => {
                    *lib.get::<$t>(concat!($n, "\0").as_bytes()).map_err(|e| format!("{}: {e}", $n))?
                };
            }
            let create: FnCreate = sym!("mpv_create", FnCreate);
            let initialize: FnInit = sym!("mpv_initialize", FnInit);
            let handle = create();
            if handle.is_null() {
                return Err("mpv_create に失敗しました".into());
            }
            let mpv = Mpv {
                handle,
                destroy: sym!("mpv_terminate_destroy", FnDestroy),
                set_option_string: sym!("mpv_set_option_string", FnSetStr),
                set_property_string: sym!("mpv_set_property_string", FnSetStr),
                command: sym!("mpv_command", FnCommand),
                wait_event: sym!("mpv_wait_event", FnWait),
                error_string: sym!("mpv_error_string", FnErr),
                get_property_string: sym!("mpv_get_property_string", FnGetStr),
                free: sym!("mpv_free", FnFree),
                _lib: lib,
            };
            let observe: FnObserve = *mpv._lib.get::<FnObserve>(b"mpv_observe_property\0").map_err(|e| e.to_string())?;

            let defaults: &[(&str, &str)] = &[
                ("config", "no"),
                ("terminal", "no"),
                ("msg-level", "all=error"),
                ("input-default-bindings", "no"),
                ("input-vo-keyboard", "no"),
                ("osc", "no"),
                ("load-scripts", "no"),
                ("ytdl", "no"),
                ("idle", "yes"),
                ("keep-open", "no"),
                ("vid", "no"),
                ("audio-display", "no"),
                ("gapless-audio", "yes"),
                ("audio-client-name", "kawaiiplayer2"),
                ("volume-max", "200"),
            ];
            for (k, v) in defaults.iter().copied().chain(extra.iter().map(|(a, b)| (a.as_str(), b.as_str()))) {
                if let Err(e) = mpv.set_option_string_checked(k, v) {
                    tracing::warn!("mpv option {k}={v}: {e}");
                }
            }
            let rc = initialize(handle);
            if rc < 0 {
                return Err(format!("mpv_initialize: {}", mpv.err(rc)));
            }
            for (id, name, fmt) in [(1u64, "time-pos", MPV_FORMAT_DOUBLE), (2, "duration", MPV_FORMAT_DOUBLE), (3, "pause", MPV_FORMAT_FLAG)] {
                let n = CString::new(name).unwrap();
                observe(handle, id, n.as_ptr(), fmt);
            }
            Ok(mpv)
        }
    }

    fn err(&self, code: c_int) -> String {
        unsafe {
            let p = (self.error_string)(code);
            if p.is_null() {
                code.to_string()
            } else {
                CStr::from_ptr(p).to_string_lossy().into_owned()
            }
        }
    }

    fn set_option_string_checked(&self, k: &str, v: &str) -> Result<(), String> {
        let (k, v) = (CString::new(k).map_err(|e| e.to_string())?, CString::new(v).map_err(|e| e.to_string())?);
        let rc = unsafe { (self.set_option_string)(self.handle, k.as_ptr(), v.as_ptr()) };
        if rc < 0 { Err(self.err(rc)) } else { Ok(()) }
    }

    pub fn set_property_string(&self, k: &str, v: &str) -> Result<(), String> {
        let (k, v) = (CString::new(k).map_err(|e| e.to_string())?, CString::new(v).map_err(|e| e.to_string())?);
        let rc = unsafe { (self.set_property_string)(self.handle, k.as_ptr(), v.as_ptr()) };
        if rc < 0 { Err(self.err(rc)) } else { Ok(()) }
    }

    /// プロパティを文字列で取得する (node 型のプロパティは JSON になる)。
    pub fn get_property_string(&self, k: &str) -> Option<String> {
        let k = CString::new(k).ok()?;
        unsafe {
            let p = (self.get_property_string)(self.handle, k.as_ptr());
            if p.is_null() {
                return None;
            }
            let s = CStr::from_ptr(p).to_string_lossy().into_owned();
            (self.free)(p as *mut c_void);
            Some(s)
        }
    }

    pub fn command(&self, args: &[&str]) -> Result<(), String> {
        let owned: Vec<CString> = args.iter().map(|a| CString::new(*a).map_err(|e| e.to_string())).collect::<Result<_, _>>()?;
        let mut ptrs: Vec<*const c_char> = owned.iter().map(|c| c.as_ptr()).collect();
        ptrs.push(std::ptr::null());
        let rc = unsafe { (self.command)(self.handle, ptrs.as_mut_ptr()) };
        if rc < 0 { Err(self.err(rc)) } else { Ok(()) }
    }

    pub fn wait_event(&self, timeout: f64) -> MpvEvent {
        unsafe {
            let ev = (self.wait_event)(self.handle, timeout);
            if ev.is_null() {
                return MpvEvent::None;
            }
            let ev = &*ev;
            match ev.event_id {
                EV_NONE => MpvEvent::None,
                EV_SHUTDOWN => MpvEvent::Shutdown,
                EV_FILE_LOADED => MpvEvent::FileLoaded,
                EV_END_FILE => {
                    if ev.data.is_null() {
                        return MpvEvent::Other;
                    }
                    let e = &*(ev.data as *const RawEndFile);
                    match e.reason {
                        0 => MpvEvent::EndEof,
                        4 => MpvEvent::EndError(self.err(e.error)),
                        _ => MpvEvent::Other,
                    }
                }
                EV_PROPERTY_CHANGE => {
                    if ev.data.is_null() {
                        return MpvEvent::Other;
                    }
                    let p = &*(ev.data as *const RawProperty);
                    if p.format == MPV_FORMAT_NONE || p.data.is_null() {
                        return MpvEvent::Other;
                    }
                    match ev.reply_userdata {
                        1 if p.format == MPV_FORMAT_DOUBLE => MpvEvent::Position(*(p.data as *const f64)),
                        2 if p.format == MPV_FORMAT_DOUBLE => MpvEvent::Duration(*(p.data as *const f64)),
                        3 if p.format == MPV_FORMAT_FLAG => MpvEvent::Paused(*(p.data as *const c_int) != 0),
                        _ => MpvEvent::Other,
                    }
                }
                _ => MpvEvent::Other,
            }
        }
    }
}

impl Drop for Mpv {
    fn drop(&mut self) {
        unsafe { (self.destroy)(self.handle) }
    }
}

// ---------- 描画 API (ソフトウェアレンダラー) ----------

#[repr(C)]
struct RenderParam {
    kind: c_int,
    data: *mut c_void,
}

const P_API_TYPE: c_int = 1;
const P_SW_SIZE: c_int = 17;
const P_SW_FORMAT: c_int = 18;
const P_SW_STRIDE: c_int = 19;
const P_SW_POINTER: c_int = 20;
const P_ADVANCED: c_int = 10;
const UPDATE_FRAME: u64 = 1;

type FnRenderCreate = unsafe extern "C" fn(*mut *mut c_void, *mut c_void, *mut RenderParam) -> c_int;
type FnRender = unsafe extern "C" fn(*mut c_void, *mut RenderParam) -> c_int;
type FnRenderUpdate = unsafe extern "C" fn(*mut c_void) -> u64;
type FnRenderFree = unsafe extern "C" fn(*mut c_void);
type FnUpdateCb = unsafe extern "C" fn(*mut c_void, Option<unsafe extern "C" fn(*mut c_void)>, *mut c_void);
type FnReportSwap = unsafe extern "C" fn(*mut c_void);

/// libmpv の描画コンテキスト (SW)。`Mpv` より先に drop すること。
pub struct RenderCtx {
    ctx: *mut c_void,
    render: FnRender,
    update: FnRenderUpdate,
    free: FnRenderFree,
    report_swap: FnReportSwap,
}

unsafe impl Send for RenderCtx {}

impl Mpv {
    pub fn raw(&self) -> *mut c_void {
        self.handle
    }

    /// `vo=libmpv` で初期化した Mpv に、SW 描画コンテキストを作る。
    /// `wake` は新しいフレームが描画可能になったときに (任意のスレッドから) 呼ばれる。
    pub fn create_render_ctx(&self, wake: unsafe extern "C" fn(*mut c_void), wake_data: *mut c_void) -> Result<RenderCtx, String> {
        unsafe {
            let create: FnRenderCreate = *self._lib.get::<FnRenderCreate>(b"mpv_render_context_create\0").map_err(|e| e.to_string())?;
            let set_cb: FnUpdateCb = *self._lib.get::<FnUpdateCb>(b"mpv_render_context_set_update_callback\0").map_err(|e| e.to_string())?;
            let mut api = b"sw\0".to_vec();
            let mut adv: c_int = 0;
            let mut params = [
                RenderParam { kind: P_API_TYPE, data: api.as_mut_ptr() as *mut c_void },
                RenderParam { kind: P_ADVANCED, data: &mut adv as *mut c_int as *mut c_void },
                RenderParam { kind: 0, data: std::ptr::null_mut() },
            ];
            let mut ctx: *mut c_void = std::ptr::null_mut();
            let rc = create(&mut ctx, self.handle, params.as_mut_ptr());
            if rc < 0 {
                return Err(format!("mpv_render_context_create: {}", self.err(rc)));
            }
            set_cb(ctx, Some(wake), wake_data);
            Ok(RenderCtx {
                ctx,
                render: *self._lib.get::<FnRender>(b"mpv_render_context_render\0").map_err(|e| e.to_string())?,
                update: *self._lib.get::<FnRenderUpdate>(b"mpv_render_context_update\0").map_err(|e| e.to_string())?,
                free: *self._lib.get::<FnRenderFree>(b"mpv_render_context_free\0").map_err(|e| e.to_string())?,
                report_swap: *self._lib.get::<FnReportSwap>(b"mpv_render_context_report_swap\0").map_err(|e| e.to_string())?,
            })
        }
    }
}

impl RenderCtx {
    /// 新しいフレームがあるか
    pub fn has_new_frame(&self) -> bool {
        unsafe { (self.update)(self.ctx) & UPDATE_FRAME != 0 }
    }

    /// `buf` (幅×高さ×4 バイト, BGR0) へ現在のフレームを描画する。
    pub fn render(&self, w: u32, h: u32, buf: &mut [u8]) -> Result<(), c_int> {
        assert!(buf.len() >= (w * h * 4) as usize);
        let mut size = [w as c_int, h as c_int];
        let mut fmt = b"bgr0\0".to_vec();
        let mut stride: usize = (w * 4) as usize;
        let mut params = [
            RenderParam { kind: P_SW_SIZE, data: size.as_mut_ptr() as *mut c_void },
            RenderParam { kind: P_SW_FORMAT, data: fmt.as_mut_ptr() as *mut c_void },
            RenderParam { kind: P_SW_STRIDE, data: &mut stride as *mut usize as *mut c_void },
            RenderParam { kind: P_SW_POINTER, data: buf.as_mut_ptr() as *mut c_void },
            RenderParam { kind: 0, data: std::ptr::null_mut() },
        ];
        let rc = unsafe { (self.render)(self.ctx, params.as_mut_ptr()) };
        if rc < 0 { Err(rc) } else { Ok(()) }
    }

    pub fn report_swap(&self) {
        unsafe { (self.report_swap)(self.ctx) }
    }
}

impl Drop for RenderCtx {
    fn drop(&mut self) {
        unsafe { (self.free)(self.ctx) }
    }
}
