// Secondary coordinates are independent of the last usable foreground pixels.
#[derive(Clone, PartialEq)]
struct ClockEdges {
    ph: H,
    tray: Rect,
    targets: Vec<(H, Rect, i32)>,
}
static EDGES: Mutex<Option<ClockEdges>> = Mutex::new(None);

unsafe fn publish_edges(host: H, ph: H, tray: Rect, targets: &[(H, Rect, i32)]) {
    if targets.is_empty() {
        return;
    }
    let next = ClockEdges {
        ph,
        tray,
        targets: targets.to_vec(),
    };
    let mut previous = EDGES.lock().unwrap();
    if previous.as_ref() != Some(&next) {
        *previous = Some(next);
        drop(previous);
        PostMessageW(host, 0x8001, 0, 0);
    }
}

// Reserve new space immediately when TrayNotifyWnd expands. Returning space
// is asymmetric: only a measurement of the secondary clock can free it.
fn guarded_edge(bar: Rect, measured: i32, prior: Rect, live: Option<Rect>) -> i32 {
    let Some(now) = live else { return measured };
    if prior.h() <= 0 || prior.h() != now.h() || prior.right != now.right || bar.h() <= 0 {
        return measured;
    }
    let growth = (now.w() - prior.w()).max(0);
    let offset =
        (i64::from(growth) * i64::from(bar.h()) + i64::from(prior.h()) - 1) / i64::from(prior.h());
    measured
        .saturating_sub(offset.min(i32::MAX as i64) as i32)
        .max(bar.left)
}

use std::sync::atomic::AtomicIsize;
static HOST: AtomicIsize = AtomicIsize::new(0);
static SIGNALLED: AtomicBool = AtomicBool::new(false);
static TRAY_HWND: AtomicIsize = AtomicIsize::new(0);

// Only request a re-evaluation. No UIA, GDI or cross-thread waits in callbacks.
unsafe extern "system" fn desktop_changed(_: H, event: U, h: H, obj: i32, child: i32, _: U, _: U) {
    if event != 3 && (obj != 0 || child != 0 || h == 0 || h != TRAY_HWND.load(Ordering::Acquire)) {
        return;
    }
    let host = HOST.load(Ordering::Acquire);
    if host != 0 && !SIGNALLED.swap(true, Ordering::AcqRel) && PostMessageW(host, 0x8004, 0, 0) == 0
    {
        SIGNALLED.store(false, Ordering::Release);
    }
}
struct DesktopEvents {
    foreground: H,
    location: H,
    owner: H,
}
impl DesktopEvents {
    unsafe fn new(host: H) -> Self {
        HOST.store(host, Ordering::Release);
        // EVENT_SYSTEM_FOREGROUND, OUTOFCONTEXT | SKIPOWNPROCESS.
        Self {
            foreground: SetWinEventHook(3, 3, 0, desktop_changed, 0, 0, 2),
            location: 0,
            owner: 0,
        }
    }
    fn pending_reset(&self) {
        SIGNALLED.store(false, Ordering::Release);
    }
    unsafe fn bind_tray(&mut self, ph: H) {
        let tray = if ph == 0 {
            0
        } else {
            FindWindowExW(ph, 0, wide("TrayNotifyWnd").as_ptr(), std::ptr::null())
        };
        TRAY_HWND.store(tray, Ordering::Release);
        if self.owner == ph && self.location != 0 {
            return;
        }
        if self.location != 0 {
            UnhookWinEvent(self.location);
            self.location = 0;
        }
        self.owner = ph;
        if ph != 0 {
            let pid = process_of(ph);
            if pid != 0 {
                self.location = SetWinEventHook(0x800b, 0x800b, 0, desktop_changed, pid, 0, 2);
            }
        }
    }
}
impl Drop for DesktopEvents {
    fn drop(&mut self) {
        HOST.store(0, Ordering::Release);
        for h in [self.foreground, self.location] {
            if h != 0 {
                unsafe {
                    UnhookWinEvent(h);
                }
            }
        }
        self.pending_reset();
    }
}
