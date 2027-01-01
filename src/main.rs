#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]
#![allow(non_snake_case)]

#[repr(C)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}
impl Rect {
    fn w(self) -> i32 {
        self.right - self.left
    }
    fn h(self) -> i32 {
        self.bottom - self.top
    }
    fn contains(self, x: i32, y: i32) -> bool {
        x >= self.left && y >= self.top && x < self.right && y < self.bottom
    }
    fn intersection(self, b: Self) -> Self {
        Self {
            left: self.left.max(b.left),
            top: self.top.max(b.top),
            right: self.right.min(b.right),
            bottom: self.bottom.min(b.bottom),
        }
    }
    fn inside(self, b: Self) -> bool {
        self.w() > 0 && self.h() > 0 && self == self.intersection(b)
    }
}
fn aligned_crop(src: Rect, bar: Rect) -> Option<Rect> {
    if src.w() <= 0 || src.h() <= 0 || bar.w() <= 0 || bar.h() <= 0 || bar.w() < bar.h() * 4 {
        return None;
    }
    let width = (i64::from(src.w()) * i64::from(bar.h()) / i64::from(src.h())) as i32;
    if width <= 0 || width > bar.w() / 3 {
        return None;
    }
    Some(Rect {
        left: bar.right - width,
        top: bar.top,
        right: bar.right,
        bottom: bar.bottom,
    })
}
fn map_point(src: Rect, dst: Rect, x: i32, y: i32) -> Option<(i32, i32)> {
    if !dst.contains(x, y) || src.w() <= 0 || src.h() <= 0 || dst.w() <= 0 || dst.h() <= 0 {
        return None;
    }
    Some((
        src.left + ((i64::from(x - dst.left) * i64::from(src.w())) / i64::from(dst.w())) as i32,
        src.top + ((i64::from(y - dst.top) * i64::from(src.h())) / i64::from(dst.h())) as i32,
    ))
}
// Estimate the original foreground premultiplied pixel from a composited tray pixel.
// Background samples are local to the same column. A near-zero alpha preserves hit testing.
fn debackground(pixel: [u8; 3], bg: [u8; 3]) -> [u8; 4] {
    let delta = (0..3)
        .map(|i| (i16::from(pixel[i]) - i16::from(bg[i])).unsigned_abs())
        .max()
        .unwrap_or(0);
    if delta < 7 {
        return [0, 0, 0, 1];
    }
    let mut alpha = 0.0f32;
    for i in 0..3 {
        let p = f32::from(pixel[i]);
        let b = f32::from(bg[i]);
        let a = if p >= b {
            (p - b) / (255.0 - b).max(1.0)
        } else {
            (b - p) / b.max(1.0)
        };
        alpha = alpha.max(a)
    }
    let a = (alpha * 255.0).ceil().clamp(1.0, 255.0) as u8;
    let mut result = [0, 0, 0, a];
    for i in 0..3 {
        result[i] = (f32::from(pixel[i]) - f32::from(bg[i]) * (1.0 - f32::from(a) / 255.0))
            .round()
            .clamp(0.0, f32::from(a)) as u8
    }
    result
}
fn map_rect(src: Rect, dst: Rect, r: Rect) -> Option<Rect> {
    let r = r.intersection(src);
    if r.w() <= 0 || r.h() <= 0 || src.w() <= 0 || src.h() <= 0 {
        return None;
    }
    let x = |v: i32| {
        dst.left + (i64::from(v - src.left) * i64::from(dst.w()) / i64::from(src.w())) as i32
    };
    let y = |v: i32| {
        dst.top + (i64::from(v - src.top) * i64::from(dst.h()) / i64::from(src.h())) as i32
    };
    Some(Rect {
        left: x(r.left),
        right: x(r.right),
        top: y(r.top),
        bottom: y(r.bottom),
    })
}
fn smooth(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
fn rounded_coverage(x: f32, y: f32, r: Rect, radius: f32) -> f32 {
    if r.w() <= 0 || r.h() <= 0 {
        return 0.0;
    }
    let rad = radius.min(r.w() as f32 / 2.0).min(r.h() as f32 / 2.0);
    let qx = (x - (r.left + r.right) as f32 / 2.0).abs() - (r.w() as f32 / 2.0 - rad);
    let qy = (y - (r.top + r.bottom) as f32 / 2.0).abs() - (r.h() as f32 / 2.0 - rad);
    let d = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - rad;
    (0.5 - d).clamp(0.0, 1.0)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn two_monitors() {
        let s = Rect {
            left: 2210,
            top: 1380,
            right: 2560,
            bottom: 1440,
        };
        let b = Rect {
            left: -2560,
            top: 1380,
            right: 0,
            bottom: 1440,
        };
        let d = aligned_crop(s, b).unwrap();
        assert_eq!(d.left, -350);
        assert_eq!(map_point(s, d, -350, 1380), Some((2210, 1380)));
        assert_eq!(map_point(s, d, -1, 1439), Some((2559, 1439)));
        assert_eq!(map_point(s, d, 0, 1439), None);
        assert!(s.inside(Rect {
            left: 0,
            top: 1380,
            right: 2560,
            bottom: 1440
        }));
    }
    #[test]
    fn scaled() {
        let s = Rect {
            left: 0,
            top: 0,
            right: 350,
            bottom: 60,
        };
        let d = aligned_crop(
            s,
            Rect {
                left: 0,
                top: 0,
                right: 2560,
                bottom: 48,
            },
        )
        .unwrap();
        assert_eq!(d.w(), 280);
        assert_eq!(map_point(s, d, d.left, 0), Some((0, 0)));
    }
    #[test]
    fn preserve_native_clock() {
        let s = Rect {
            left: 2210,
            top: 1380,
            right: 2424,
            bottom: 1440,
        };
        let b = Rect {
            left: -2560,
            top: 1380,
            right: -126,
            bottom: 1440,
        };
        let d = aligned_crop(s, b).unwrap();
        assert_eq!(
            d,
            Rect {
                left: -340,
                top: 1380,
                right: -126,
                bottom: 1440
            }
        );
        assert_eq!(map_point(s, d, -340, 1400), Some((2210, 1400)));
        assert_eq!(map_point(s, d, -126, 1400), None);
    }
    #[test]
    fn transparent() {
        assert_eq!(debackground([32, 33, 34], [32, 33, 34]), [0, 0, 0, 1]);
        assert_eq!(
            debackground([255, 255, 255], [32, 32, 32]),
            [255, 255, 255, 255]
        );
        let q = debackground([144, 144, 144], [32, 32, 32]);
        assert!(q[3] >= 120 && q[3] < 140);
        assert!(q[0] <= q[3]);
    }
    #[test]
    fn hover_geometry() {
        let s = Rect {
            left: 2210,
            top: 1380,
            right: 2424,
            bottom: 1440,
        };
        let d = Rect {
            left: -340,
            top: 1380,
            right: -126,
            bottom: 1440,
        };
        let b = Rect {
            left: 2209,
            top: 1380,
            right: 2249,
            bottom: 1440,
        };
        assert_eq!(map_rect(s, d, b).unwrap().left, -340);
        assert_eq!(smooth(0.5), 0.5);
        assert!(
            rounded_coverage(
                5.5,
                5.5,
                Rect {
                    left: 0,
                    top: 0,
                    right: 10,
                    bottom: 10
                },
                3.0
            ) > 0.99
        );
        assert!(
            rounded_coverage(
                0.0,
                0.0,
                Rect {
                    left: 0,
                    top: 0,
                    right: 10,
                    bottom: 10
                },
                3.0
            ) < 0.1
        );
    }
    #[test]
    fn fail_closed() {
        assert!(aligned_crop(
            Rect {
                left: 0,
                top: 0,
                right: 700,
                bottom: 60
            },
            Rect {
                left: 0,
                top: 0,
                right: 960,
                bottom: 60
            }
        )
        .is_none());
        assert!(aligned_crop(Rect::default(), Rect::default()).is_none());
    }
}
#[cfg(windows)]
mod win {
    use super::*;
    use std::{
        cell::RefCell,
        ffi::c_void,
        ptr::null_mut,
        sync::{
            atomic::{AtomicBool, Ordering},
            Mutex,
        },
        time::{Duration, Instant},
    };
    type H = isize;
    type U = u32;
    type B = i32;
    const WS_POPUP: U = 0x80000000;
    const WS_EX_TOOLWINDOW: U = 0x80;
    const WS_EX_NOACTIVATE: U = 0x08000000;
    const WS_EX_TOPMOST: U = 8;
    const WS_EX_LAYERED: U = 0x80000;
    const WS_EX_TRANSPARENT: U = 0x20;
    const WM_TIMER: U = 0x113;
    const WM_MOUSEMOVE: U = 0x200;
    const WM_MOUSELEAVE: U = 0x2a3;
    const WM_LBUTTONDOWN: U = 0x201;
    const WM_MOUSEACTIVATE: U = 0x21;
    const WM_LBUTTONUP: U = 0x202;
    const WM_DESTROY: U = 2;
    const WM_CLOSE: U = 0x10;
    const WM_DISPLAYCHANGE: U = 0x7e;
    const WM_SETTINGCHANGE: U = 0x1a;
    const SW_HIDE: i32 = 0;
    const SW_SHOWNOACTIVATE: i32 = 4;
    const SWP_NOACTIVATE: U = 0x10;
    const SWP_SHOWWINDOW: U = 0x40;
    const HWND_TOPMOST: H = -1;
    #[repr(C)]
    #[derive(Default, Copy, Clone)]
    struct Point {
        x: i32,
        y: i32,
    }
    #[repr(C)]
    struct Size {
        cx: i32,
        cy: i32,
    }
    #[repr(C)]
    struct Msg {
        hwnd: H,
        message: U,
        wparam: usize,
        lparam: isize,
        time: U,
        pt: Point,
        private: U,
    }
    #[repr(C)]
    struct WndClass {
        size: U,
        style: U,
        proc: Option<unsafe extern "system" fn(H, U, usize, isize) -> isize>,
        cls_extra: i32,
        wnd_extra: i32,
        instance: H,
        icon: H,
        cursor: H,
        brush: H,
        menu: *const u16,
        class: *const u16,
        icon_small: H,
    }
    #[repr(C)]
    struct BitmapInfo {
        size: U,
        width: i32,
        height: i32,
        planes: u16,
        bit_count: u16,
        compression: U,
        size_image: U,
        xppm: i32,
        yppm: i32,
        used: U,
        important: U,
        color: U,
    }
    #[repr(C)]
    struct Blend {
        op: u8,
        flags: u8,
        alpha: u8,
        format: u8,
    }
    #[repr(C)]
    struct TrackMouse {
        size: U,
        flags: U,
        hwnd: H,
        hover_time: U,
    }
    #[repr(C)]
    struct MonitorInfo {
        size: U,
        monitor: Rect,
        work: Rect,
        flags: U,
    }
    #[repr(C)]
    struct Guid {
        a: U,
        b: u16,
        c: u16,
        d: [u8; 8],
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleW(n: *const u16) -> H;
        fn CreateMutexW(a: *mut c_void, owner: B, name: *const u16) -> H;
        fn GetLastError() -> U;
        fn CloseHandle(h: H) -> B;
    }
    #[link(name = "user32")]
    extern "system" {
        fn SetProcessDpiAwarenessContext(v: H) -> B;
        fn EnumWindows(cb: unsafe extern "system" fn(H, isize) -> B, p: isize) -> B;
        fn EnumChildWindows(h: H, cb: unsafe extern "system" fn(H, isize) -> B, p: isize) -> B;
        fn GetClassNameW(h: H, s: *mut u16, n: i32) -> i32;
        fn FindWindowW(c: *const u16, t: *const u16) -> H;
        fn FindWindowExW(p: H, a: H, c: *const u16, t: *const u16) -> H;
        fn GetWindowRect(h: H, r: *mut Rect) -> B;
        fn IsWindowVisible(h: H) -> B;
        fn IsWindow(h: H) -> B;
        fn IsIconic(h: H) -> B;
        fn GetForegroundWindow() -> H;
        fn GetCursorPos(p: *mut Point) -> B;
        fn GetAncestor(h: H, f: U) -> H;
        fn WindowFromPoint(p: Point) -> H;
        fn GetWindowThreadProcessId(h: H, p: *mut U) -> U;
        fn MonitorFromWindow(h: H, f: U) -> H;
        fn GetMonitorInfoW(h: H, p: *mut MonitorInfo) -> B;
        fn RegisterClassExW(c: *const WndClass) -> u16;
        fn CreateWindowExW(
            ex: U,
            c: *const u16,
            t: *const u16,
            s: U,
            x: i32,
            y: i32,
            w: i32,
            h: i32,
            parent: H,
            m: H,
            inst: H,
            param: *mut c_void,
        ) -> H;
        fn DefWindowProcW(h: H, m: U, w: usize, l: isize) -> isize;
        fn DestroyWindow(h: H) -> B;
        fn ShowWindow(h: H, n: i32) -> B;
        fn SetWindowPos(h: H, after: H, x: i32, y: i32, w: i32, ht: i32, flags: U) -> B;
        fn TrackMouseEvent(t: *mut TrackMouse) -> B;
        fn GetDpiForWindow(h: H) -> U;
        fn DrawTextW(dc: H, text: *const u16, n: i32, r: *mut Rect, flags: U) -> i32;
        fn UpdateLayeredWindow(
            h: H,
            destdc: H,
            dest: *const Point,
            size: *const Size,
            srcdc: H,
            src: *const Point,
            key: U,
            blend: *const Blend,
            flags: U,
        ) -> B;
        fn SetTimer(h: H, id: usize, ms: U, cb: *mut c_void) -> usize;
        fn KillTimer(h: H, id: usize) -> B;
        fn GetMessageW(m: *mut Msg, h: H, min: U, max: U) -> B;
        fn TranslateMessage(m: *const Msg) -> B;
        fn DispatchMessageW(m: *const Msg) -> isize;
        fn PostQuitMessage(x: i32);
        fn LoadCursorW(inst: H, name: *const u16) -> H;
    }
    #[link(name = "gdi32")]
    extern "system" {
        fn CreateCompatibleDC(h: H) -> H;
        fn DeleteDC(h: H) -> B;
        fn CreateDIBSection(
            dc: H,
            info: *const BitmapInfo,
            usage: U,
            bits: *mut *mut c_void,
            section: H,
            offset: U,
        ) -> H;
        fn SelectObject(dc: H, obj: H) -> H;
        fn DeleteObject(h: H) -> B;
        fn CreateFontW(
            height: i32,
            width: i32,
            escape: i32,
            orient: i32,
            weight: i32,
            italic: U,
            underline: U,
            strike: U,
            charset: U,
            out: U,
            clip: U,
            quality: U,
            pitch: U,
            face: *const u16,
        ) -> H;
        fn SetBkMode(h: H, m: i32) -> i32;
        fn SetTextColor(h: H, c: U) -> U;
    }
    struct Dib {
        dc: H,
        bmp: H,
        old: H,
        bits: *mut u8,
        len: usize,
    }
    impl Drop for Dib {
        fn drop(&mut self) {
            unsafe {
                SelectObject(self.dc, self.old);
                DeleteObject(self.bmp);
                DeleteDC(self.dc);
            }
        }
    }
    impl Dib {
        unsafe fn new(w: i32, h: i32) -> Option<Self> {
            if !(1..=8192).contains(&w) || !(1..=256).contains(&h) {
                return None;
            }
            let dc = CreateCompatibleDC(0);
            if dc == 0 {
                return None;
            };
            let info = BitmapInfo {
                size: 40,
                width: w,
                height: -h,
                planes: 1,
                bit_count: 32,
                compression: 0,
                size_image: 0,
                xppm: 0,
                yppm: 0,
                used: 0,
                important: 0,
                color: 0,
            };
            let mut bits = null_mut();
            let bmp = CreateDIBSection(dc, &info, 0, &mut bits, 0, 0);
            if bmp == 0 || bits.is_null() {
                if bmp != 0 {
                    DeleteObject(bmp);
                }
                DeleteDC(dc);
                return None;
            }
            let old = SelectObject(dc, bmp);
            if old == 0 || old == -1 {
                DeleteObject(bmp);
                DeleteDC(dc);
                return None;
            }
            let len = (w * h * 4) as usize;
            std::ptr::write_bytes(bits as *mut u8, 0, len);
            Some(Self {
                dc,
                bmp,
                old,
                bits: bits as *mut u8,
                len,
            })
        }
    }
    #[link(name = "oleaut32")]
    extern "system" {
        fn SysStringLen(s: *mut u16) -> U;
        fn SysFreeString(s: *mut u16);
    }
    #[link(name = "ole32")]
    extern "system" {
        fn CoInitializeEx(p: *mut c_void, f: U) -> i32;
        fn CoUninitialize();
        fn CoCreateInstance(
            c: *const Guid,
            o: *mut c_void,
            ctx: U,
            i: *const Guid,
            p: *mut *mut c_void,
        ) -> i32;
    }
    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }
    unsafe fn wrect(hwnd: H) -> Option<Rect> {
        let mut r = Rect::default();
        (GetWindowRect(hwnd, &mut r) != 0 && r.w() > 0 && r.h() > 0).then_some(r)
    }
    unsafe fn cls(h: H) -> String {
        let mut b = [0u16; 128];
        let n = GetClassNameW(h, b.as_mut_ptr(), 128).max(0) as usize;
        String::from_utf16_lossy(&b[..n])
    }
    unsafe fn primary() -> Option<(H, Rect, Rect)> {
        let p = FindWindowW(wide("Shell_TrayWnd").as_ptr(), std::ptr::null());
        if p == 0 || IsWindowVisible(p) == 0 {
            return None;
        }
        let tr = FindWindowExW(p, 0, wide("TrayNotifyWnd").as_ptr(), std::ptr::null());
        if tr == 0 || IsWindowVisible(tr) == 0 {
            return None;
        }
        let b = wrect(p)?;
        let s = wrect(tr)?;
        if !s.inside(b) || s.w() > b.w() / 3 || b.w() < b.h() * 4 || s.right != b.right {
            return None;
        }
        Some((p, b, s))
    }
    unsafe extern "system" fn enum_secondary(h: H, p: isize) -> B {
        if cls(h) == "Shell_SecondaryTrayWnd" {
            (*(p as *mut Vec<H>)).push(h)
        }
        1
    }
    struct Overlap {
        r: Rect,
        hit: bool,
    }
    unsafe extern "system" fn check_overlap(h: H, p: isize) -> B {
        let v = &mut *(p as *mut Overlap);
        if IsWindowVisible(h) != 0 && cls(h) == "MSTaskListWClass" {
            if let Some(r) = wrect(h) {
                let q = r.intersection(v.r);
                if q.w() > 0 && q.h() > 0 {
                    v.hit = true;
                    return 0;
                }
            }
        }
        1
    }
    unsafe fn is_fullscreen(target: H, bar: Rect) -> bool {
        let m = MonitorFromWindow(target, 0);
        if m == 0 {
            return true;
        }
        let mut mi = MonitorInfo {
            size: std::mem::size_of::<MonitorInfo>() as U,
            monitor: Rect::default(),
            work: Rect::default(),
            flags: 0,
        };
        if GetMonitorInfoW(m, &mut mi) == 0 {
            return true;
        }
        if !bar.inside(mi.monitor) {
            return true;
        }
        let m = mi.monitor;
        let covers = |h| {
            h != 0
                && h != target
                && IsIconic(h) == 0
                && wrect(h).is_some_and(|r| covers_monitor(r, m))
                && !matches!(
                    cls(h).as_str(),
                    "Shell_TrayWnd"
                        | "Shell_SecondaryTrayWnd"
                        | "Shell_InputSwitchDismissOverlay"
                        | "Shell_InputSwitchTopLevelWindow"
                        | "Progman"
                        | "WorkerW"
                )
                && visible_shell(h)
        };
        if covers(GetForegroundWindow()) {
            return true;
        }
        // Borderless viewers may be visible before they receive focus or
        // while the user is working on the other display. Hit tests only.
        let root = |x, y| GetAncestor(WindowFromPoint(Point { x, y }), 2);
        let center = root(m.left + m.w() / 2, m.top + m.h() / 2);
        covers(center) && root(m.right - m.w() / 4, bar.top - bar.h() / 2) == center
    }
    fn covers_monitor(f: Rect, monitor: Rect) -> bool {
        f.left <= monitor.left + 2
            && f.top <= monitor.top + 2
            && f.right >= monitor.right - 2
            && f.bottom >= monitor.bottom - 2
    }
    // IUIAutomation ABI indexes are from the Windows SDK UIAutomationClient.h.
    struct Com(*mut c_void);
    impl Drop for Com {
        fn drop(&mut self) {
            unsafe {
                if !self.0.is_null() {
                    let f: unsafe extern "system" fn(*mut c_void) -> U =
                        std::mem::transmute(method(self.0, 2));
                    f(self.0);
                }
            }
        }
    }
    unsafe fn method(p: *mut c_void, i: usize) -> *const c_void {
        *(*(p as *const *const *const c_void)).add(i)
    }
    unsafe fn element_bounds(e: &Com) -> Option<Rect> {
        let f: unsafe extern "system" fn(*mut c_void, *mut Rect) -> i32 =
            std::mem::transmute(method(e.0, 43));
        let mut r = Rect::default();
        (f(e.0, &mut r) >= 0 && r.w() > 0 && r.h() > 0).then_some(r)
    }
    unsafe fn pid(e: &Com) -> Option<U> {
        let f: unsafe extern "system" fn(*mut c_void, *mut U) -> i32 =
            std::mem::transmute(method(e.0, 20));
        let mut p = 0;
        (f(e.0, &mut p) >= 0).then_some(p)
    }
    unsafe fn get_text(e: &Com, index: usize) -> String {
        let f: unsafe extern "system" fn(*mut c_void, *mut *mut u16) -> i32 =
            std::mem::transmute(method(e.0, index));
        let mut b = null_mut();
        let hr = f(e.0, &mut b);
        if b.is_null() {
            return String::new();
        }
        let n = SysStringLen(b) as usize;
        let st = if hr >= 0 && n <= 256 {
            String::from_utf16_lossy(std::slice::from_raw_parts(b, n))
        } else {
            String::new()
        };
        SysFreeString(b);
        st
    }
    struct Automation(Com);
    struct Co;
    impl Drop for Co {
        fn drop(&mut self) {
            unsafe { CoUninitialize() }
        }
    }
    unsafe fn open_automation() -> Option<(Co, Automation)> {
        let hr = CoInitializeEx(null_mut(), 0);
        if hr < 0 {
            return None;
        }
        let co = Co;
        let clsid = Guid {
            a: 0xff48dba4,
            b: 0x60ef,
            c: 0x4201,
            d: [0xaa, 0x87, 0x54, 0x10, 0x3e, 0xef, 0x59, 0x4e],
        };
        let iid = Guid {
            a: 0x30cbe57d,
            b: 0xd9d0,
            c: 0x452a,
            d: [0xab, 0x13, 0x7a, 0xc5, 0xac, 0x48, 0x25, 0xee],
        };
        let mut p = null_mut();
        if CoCreateInstance(&clsid, null_mut(), 1, &iid, &mut p) < 0 || p.is_null() {
            return None;
        }
        Some((co, Automation(Com(p))))
    }
    impl Automation {
        unsafe fn elements(&self, h: H) -> Vec<Com> {
            let a = self.0 .0;
            let from: unsafe extern "system" fn(*mut c_void, H, *mut *mut c_void) -> i32 =
                std::mem::transmute(method(a, 6));
            let mut p = null_mut();
            if from(a, h, &mut p) < 0 || p.is_null() {
                return vec![];
            }
            let root = Com(p);
            let create: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32 =
                std::mem::transmute(method(a, 21));
            let mut cp = null_mut();
            if create(a, &mut cp) < 0 || cp.is_null() {
                return vec![];
            }
            let cond = Com(cp);
            let find: unsafe extern "system" fn(
                *mut c_void,
                i32,
                *mut c_void,
                *mut *mut c_void,
            ) -> i32 = std::mem::transmute(method(root.0, 6));
            let mut ap = null_mut();
            if find(root.0, 4, cond.0, &mut ap) < 0 || ap.is_null() {
                return vec![];
            }
            let array = Com(ap);
            let len: unsafe extern "system" fn(*mut c_void, *mut i32) -> i32 =
                std::mem::transmute(method(array.0, 3));
            let mut n = 0;
            if len(array.0, &mut n) < 0 || !(0..=512).contains(&n) {
                return vec![];
            };
            let get: unsafe extern "system" fn(*mut c_void, i32, *mut *mut c_void) -> i32 =
                std::mem::transmute(method(array.0, 4));
            let mut out = vec![];
            for i in 0..n {
                let mut p = null_mut();
                if get(array.0, i, &mut p) >= 0 && !p.is_null() {
                    out.push(Com(p))
                }
            }
            out
        }
    }
    unsafe fn try_action(e: &Com) -> bool {
        let get: unsafe extern "system" fn(*mut c_void, i32, *const Guid, *mut *mut c_void) -> i32 =
            std::mem::transmute(method(e.0, 14));
        let iid = Guid {
            a: 0xfb377fbe,
            b: 0x8ea6,
            c: 0x46d5,
            d: [0x9c, 0x73, 0x64, 0x99, 0x64, 0x2d, 0x30, 0x59],
        };
        let mut p = null_mut();
        if get(e.0, 10000, &iid, &mut p) < 0 || p.is_null() {
            return false;
        }
        let pattern = Com(p);
        let f: unsafe extern "system" fn(*mut c_void) -> i32 =
            std::mem::transmute(method(pattern.0, 3));
        f(pattern.0) >= 0
    }
    unsafe fn monitor_rect(h: H) -> Option<Rect> {
        let m = MonitorFromWindow(h, 0);
        if m == 0 {
            return None;
        }
        let mut mi = MonitorInfo {
            size: std::mem::size_of::<MonitorInfo>() as U,
            monitor: Rect::default(),
            work: Rect::default(),
            flags: 0,
        };
        (GetMonitorInfoW(m, &mut mi) != 0).then_some(mi.monitor)
    }

    include!("source.rs");
    include!("geometry.rs");
    include!("paint.rs");
    include!("actions.rs");
    #[cfg(feature = "pointer-test")]
    include!("pointer.rs");
    #[cfg(test)]
    include!("tests.rs");
    unsafe fn update(instance: H, class: *const u16) {
        let frame = SCENE.lock().unwrap().clone();
        let p = primary();
        let edges = EDGES.lock().unwrap().clone();
        OVERLAYS.with(|cell| {
            let Ok(mut os) = cell.try_borrow_mut() else {
                return;
            };
            os.retain_mut(|o| {
                if IsWindow(o.bar) == 0
                    || IsWindow(o.window) == 0
                    || GetWindow(o.window, 4) != o.bar
                {
                    drop_overlay(o);
                    return false;
                }
                if frame
                    .as_ref()
                    .is_none_or(|f| !f.layout.targets.iter().any(|t| t.0 == o.bar))
                {
                    hide(o)
                }
                true
            });
            let Some(f) = frame else { return };
            let l = &f.layout;
            for &(bar, br, right) in &l.targets {
                let limit = edges
                    .as_ref()
                    .filter(|e| e.ph == l.ph)
                    .and_then(|e| {
                        e.targets
                            .iter()
                            .find(|t| t.0 == bar && t.1 == br)
                            .map(|t| (e.tray, t.2))
                    })
                    .unwrap_or((l.tray, right));
                let right = guarded_edge(br, limit.1, limit.0, p.map(|v| v.2));
                let dst = aligned_crop(l.src, Rect { right, ..br });
                let index = os.iter().position(|o| o.bar == bar);
                let valid = dst.filter(|d| {
                    // TrayNotifyWnd expands and contracts when privacy indicators
                    // or the notification bell change. Swap only complete scenes.
                    // Never hide a valid secondary mirror just because the next
                    // primary snapshot has not arrived yet.
                    let stable_source = p == Some((l.ph, l.bar, l.tray))
                        || (IsWindowVisible(l.ph) != 0
                            && wrect(l.ph) == Some(l.bar)
                            && cls(l.ph) == "Shell_TrayWnd"
                            && process_of(l.ph) == process_of(bar)
                            && p.is_none_or(|(ph, b, _)| ph == l.ph && b == l.bar));
                    if !stable_source
                        || wrect(bar) != Some(br)
                        || IsWindowVisible(bar) == 0
                        || is_fullscreen(bar, br)
                    {
                        return false;
                    }
                    let mut check = Overlap { r: *d, hit: false };
                    EnumChildWindows(bar, check_overlap, &mut check as *mut _ as H);
                    !check.hit
                });
                let Some(dst) = valid else {
                    if let Some(i) = index {
                        hide(&mut os[i])
                    }
                    continue;
                };
                let o = if let Some(i) = index {
                    &mut os[i]
                } else {
                    // Owned popup: the window manager maintains relative order. Never promote
                    // a foreign window or compete with the shell's input dismissal surface.
                    let window = CreateWindowExW(
                        if cfg!(feature = "pointer-test") {
                            0x40000 | WS_EX_LAYERED
                        } else {
                            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED
                        },
                        class,
                        wide("IrisTray Mirror").as_ptr(),
                        WS_POPUP,
                        dst.left,
                        dst.top,
                        dst.w(),
                        dst.h(),
                        bar,
                        0,
                        instance,
                        null_mut(),
                    );
                    if window == 0 {
                        continue;
                    }
                    if GetWindow(window, 4) != bar {
                        DestroyWindow(window);
                        continue;
                    }
                    #[cfg(feature = "pointer-test")]
                    clock_probe(window, bar);
                    os.push(Overlay {
                        window,
                        bar,
                        frame: f.clone(),
                        dst,
                        shown: false,
                        hover: Hover::new(),
                    });
                    os.last_mut().unwrap()
                };
                // Explorer can temporarily hide its owned windows without
                // touching our state. Reconcile this only after all guards,
                // including the fullscreen guard, have passed.
                let visible = IsWindowVisible(o.window) != 0;
                if !o.shown
                    || !visible
                    || o.dst != dst
                    || wrect(o.window) != Some(dst)
                    || !Arc::ptr_eq(&o.frame, &f)
                {
                    if o.dst != dst
                        || o.frame.layout.ph != l.ph
                        || o.frame
                            .layout
                            .buttons
                            .iter()
                            .map(|b| (&b.id, b.hit, b.enabled))
                            .ne(l.buttons.iter().map(|b| (&b.id, b.hit, b.enabled)))
                    {
                        cancel(o);
                    }
                    if draw_layer(o.window, &f, dst, &o.hover) {
                        o.frame = f.clone();
                        o.dst = dst;
                        if !visible {
                            ShowWindow(o.window, SW_SHOWNOACTIVATE);
                        }
                        o.shown = IsWindowVisible(o.window) != 0;
                    }
                }
                check_owner_order(o);
            }
        });
    }
    unsafe extern "system" fn hostproc(h: H, msg: U, w: usize, l: isize) -> isize {
        if msg == WM_DESTROY {
            PostQuitMessage(0);
            return 0;
        }
        DefWindowProcW(h, msg, w, l)
    }
    pub fn run() {
        unsafe {
            SetProcessDpiAwarenessContext(-4);
            let mutex = CreateMutexW(
                null_mut(),
                0,
                wide("Local\\IrisTrayMirror-2026-v1").as_ptr(),
            );
            if mutex == 0 {
                return;
            }
            if GetLastError() == 183 {
                CloseHandle(mutex);
                return;
            }
            let instance = GetModuleHandleW(std::ptr::null());
            let name = wide("IrisTrayMirrorOverlayV1");
            let host = wide("IrisTrayMirrorHostV1");
            let mut wc = WndClass {
                size: std::mem::size_of::<WndClass>() as U,
                style: 0,
                proc: Some(wndproc),
                cls_extra: 0,
                wnd_extra: 0,
                instance,
                icon: 0,
                cursor: LoadCursorW(0, 32512usize as *const u16),
                brush: 0,
                menu: std::ptr::null(),
                class: name.as_ptr(),
                icon_small: 0,
            };
            if RegisterClassExW(&wc) == 0 {
                CloseHandle(mutex);
                return;
            }
            let tip = wide("IrisTrayMirrorTooltipV1");
            wc.class = tip.as_ptr();
            if RegisterClassExW(&wc) == 0 {
                CloseHandle(mutex);
                return;
            }
            wc.proc = Some(hostproc);
            wc.class = host.as_ptr();
            if RegisterClassExW(&wc) == 0 {
                CloseHandle(mutex);
                return;
            }
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                host.as_ptr(),
                host.as_ptr(),
                WS_POPUP,
                0,
                0,
                1,
                1,
                0,
                0,
                instance,
                null_mut(),
            );
            if hwnd == 0 {
                CloseHandle(mutex);
                return;
            }
            if SetTimer(hwnd, 1, 90, null_mut()) == 0 {
                DestroyWindow(hwnd);
                CloseHandle(mutex);
                return;
            }

            let producer = std::thread::spawn(move || worker(hwnd));
            let mut observer = DesktopEvents::new(hwnd);
            let mut last_bar = None;
            let mut msg: Msg = std::mem::zeroed();
            update(instance, name.as_ptr());
            loop {
                let r = GetMessageW(&mut msg, 0, 0, 0);
                if r <= 0 {
                    break;
                }
                if msg.hwnd == hwnd
                    && matches!(
                        msg.message,
                        WM_TIMER
                            | WM_SETTINGCHANGE
                            | WM_DISPLAYCHANGE
                            | 0x8001
                            | 0x8004
                            | 0x031a
                            | 0x02e0
                    )
                {
                    if msg.message == 0x8004 {
                        observer.pending_reset();
                        // Some photo viewers resize just after activation.
                        SetTimer(hwnd, 4, 32, null_mut());
                    }
                    if msg.message == WM_TIMER && msg.wparam == 4 {
                        KillTimer(hwnd, 4);
                    }
                    let now_bar = primary();
                    if now_bar != last_bar {
                        last_bar = now_bar;
                        observer.bind_tray(now_bar.map(|v| v.0).unwrap_or(0));
                        producer.thread().unpark();
                    }
                    if !matches!(msg.message, WM_TIMER | 0x8001 | 0x8004) {
                        REFRESH.store(true, Ordering::Relaxed);
                    }
                    update(instance, name.as_ptr());
                } else {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            drop(observer);
            KillTimer(hwnd, 4);
            KillTimer(hwnd, 1);

            OVERLAYS.with(|c| {
                for o in c.borrow_mut().iter_mut() {
                    drop_overlay(o)
                }
            });
            CloseHandle(mutex);
        }
    }
}
#[cfg(windows)]
fn main() {
    win::run()
}
#[cfg(not(windows))]
fn main() {
    eprintln!("Windows only")
}
