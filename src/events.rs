// Short-lived, out-of-process notifications only. The callback never calls
// Shell, changes windows, or shares state with the application message loop.
#[link(name = "user32")]
extern "system" {
    fn SetWinEventHook(
        first: U,
        last: U,
        module: H,
        call: unsafe extern "system" fn(H, U, H, i32, i32, U, U),
        pid: U,
        tid: U,
        flags: U,
    ) -> H;
    fn UnhookWinEvent(h: H) -> B;
    fn MsgWaitForMultipleObjectsEx(n: U, handles: *const H, ms: U, mask: U, flags: U) -> U;
    #[link_name = "PeekMessageW"]
    fn watcher_peek(m: *mut Msg, h: H, a: U, b: U, flags: U) -> B;
}
unsafe extern "system" fn wake(_: H, _: U, _: H, _: i32, _: i32, _: U, _: U) {}
#[link(name = "kernel32")]
extern "system" {
    fn CreateWaitableTimerExW(attr: *const c_void, name: *const u16, flags: U, access: U) -> H;
    fn SetWaitableTimer(
        timer: H,
        due: *const i64,
        period: i32,
        callback: *const c_void,
        arg: *const c_void,
        resume: B,
    ) -> B;
}
struct ShellEvents([H; 3], H);
impl ShellEvents {
    unsafe fn new(pid: U, tip: bool) -> Self {
        let timer = CreateWaitableTimerExW(std::ptr::null(), std::ptr::null(), 2, 0x100002);
        if pid == 0 {
            return Self([0; 3], timer);
        }
        // EVENT_OBJECT_SHOW, LOCATIONCHANGE, UNCLOAKED. WinEvent delivery
        // wakes this thread. Actual state/identity is always read again.
        Self(
            [0x8002, if tip { 0x8000 } else { 0x800b }, 0x8018]
                .map(|id| SetWinEventHook(id, id, 0, wake, pid, 0, 2)),
            timer,
        )
    }
    unsafe fn wait(&self, ms: U) {
        // Short local deadline. No changes to the system timer resolution.
        let armed = ms == 1
            && self.1 != 0
            && SetWaitableTimer(self.1, &-5000, 0, std::ptr::null(), std::ptr::null(), 0) != 0;
        MsgWaitForMultipleObjectsEx(armed as U, &self.1, if armed { 8 } else { ms }, 0x04ff, 4);
        let mut m: Msg = std::mem::zeroed();
        for _ in 0..16 {
            if watcher_peek(&mut m, 0, 0, 0, 1) == 0 {
                break;
            }
            DispatchMessageW(&m);
        }
    }
}
impl Drop for ShellEvents {
    fn drop(&mut self) {
        if self.1 != 0 {
            unsafe {
                CloseHandle(self.1);
            }
        }
        for h in self.0 {
            if h != 0 {
                unsafe {
                    UnhookWinEvent(h);
                }
            }
        }
    }
}
unsafe fn event_source(ph: H, action: Action) -> U {
    if action != Action::Quick {
        return process_of(ph);
    }
    let h = FindWindowW(wide("ControlCenterWindow").as_ptr(), std::ptr::null());
    if trusted(ph, h, action) {
        process_of(h)
    } else {
        0
    }
}
