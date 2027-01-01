include!("events.rs");
// Re-resolve the exact accessible button immediately before invoking it.
// Shell itself owns the UI, navigation, keyboard layouts and audio state.
unsafe fn invoke(ph: H, b: &Button) -> bool {
    resolved(ph, b, |e| try_action(e))
}
unsafe fn resolved(ph: H, b: &Button, call: impl FnOnce(&Com) -> bool) -> bool {
    let Some((p, bar, tray)) = primary() else {
        return false;
    };
    if ph != p || !b.enabled || !b.hit.inside(bar) || b.hit.left < tray.left - bar.h() / 12 {
        return false;
    }
    let mut owner = 0;
    GetWindowThreadProcessId(ph, &mut owner);
    if owner == 0 {
        return false;
    }
    let Some((_co, a)) = open_automation() else {
        return false;
    };
    for e in a.elements(ph) {
        if element_bounds(&e) == Some(b.hit)
            && pid(&e) == Some(owner)
            && get_text(&e, 29) == b.id
            && get_text(&e, 30) == b.class
            && enabled(&e)
        {
            // Audio/network names vary with status. The chevron changes its name while open.
            if b.action != Action::Quick {
                let help = get_text(&e, 31);
                let name = if help.trim().is_empty() {
                    get_text(&e, 23)
                } else {
                    help
                };
                if b.action == Action::Overflow {
                    if !overflow_name(&name) {
                        return false;
                    }
                } else if name != b.label {
                    return false;
                }
            }
            return call(&e);
        }
    }
    false
}
#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryExW(n: *const u16, h: H, flags: U) -> H;
    fn GetProcAddress(h: H, n: *const u8) -> *const c_void;
}
unsafe fn uncloaked(h: H) -> bool {
    type DwmGet = unsafe extern "system" fn(H, U, *mut i32, U) -> i32;
    static GET: std::sync::OnceLock<Option<DwmGet>> = std::sync::OnceLock::new();
    let f = GET.get_or_init(|| {
        let m = LoadLibraryExW(wide("dwmapi.dll").as_ptr(), 0, 0x800);
        if m == 0 {
            return None;
        }
        let p = GetProcAddress(m, b"DwmGetWindowAttribute\0".as_ptr());
        if p.is_null() {
            None
        } else {
            Some(std::mem::transmute(p))
        }
    });
    let Some(f) = f else { return false };
    let mut c = 0;
    f(h, 14, &mut c, 4) >= 0 && c == 0
}
#[link(name = "kernel32")]
extern "system" {
    fn QueryFullProcessImageNameW(h: H, f: U, b: *mut u16, n: *mut U) -> B;
}
unsafe fn image_name(pid: U) -> String {
    let proc = OpenProcess(0x1000, 0, pid);
    if proc == 0 {
        return String::new();
    }
    let mut buf = [0u16; 512];
    let mut len = 512;
    let ok = QueryFullProcessImageNameW(proc, 0, buf.as_mut_ptr(), &mut len);
    CloseHandle(proc);
    if ok != 0 {
        String::from_utf16_lossy(&buf[..len as usize])
    } else {
        String::new()
    }
}

// Only the documented Win32 calls are stable. These three class names were
// measured on 26200.9445. No broad XAML match or screen-covering dismiss HWND.
#[link(name = "kernel32")]
extern "system" {
    fn OpenProcess(access: U, inherit: B, id: U) -> H;
    fn GetWindowsDirectoryW(p: *mut u16, n: U) -> U;
}
fn overflow_name(label: &str) -> bool {
    matches!(
        label.trim().to_lowercase().as_str(),
        "показать скрытые значки"
            | "показать скрытые значки скрыть"
            | "скрытые значки"
            | "show hidden icons"
            | "show hidden icons hide"
            | "hidden icons"
    )
}
fn native_class(action: Action) -> Option<&'static str> {
    match action {
        Action::Overflow => Some("TopLevelWindowForOverflowXamlIsland"),
        Action::Language => Some("Shell_InputSwitchTopLevelWindow"),
        Action::Quick => Some("ControlCenterWindow"),
        Action::Shell => None,
    }
}
unsafe fn process_of(h: H) -> U {
    let mut id = 0;
    GetWindowThreadProcessId(h, &mut id);
    id
}
unsafe fn trusted(ph: H, h: H, action: Action) -> bool {
    if h == 0 || native_class(action) != Some(cls(h).as_str()) {
        return false;
    }
    let id = process_of(h);
    if id == 0 {
        return false;
    }
    let mut buf = [0u16; 512];
    let n = GetWindowsDirectoryW(buf.as_mut_ptr(), 512) as usize;
    if n == 0 || n >= buf.len() {
        return false;
    }
    let root = String::from_utf16_lossy(&buf[..n]);
    let exe = image_name(id);
    match action {
        Action::Overflow | Action::Language => {
            id == process_of(ph) && exe.eq_ignore_ascii_case(&format!("{root}\\explorer.exe"))
        }
        Action::Quick => exe.eq_ignore_ascii_case(&format!("{root}\\System32\\ShellHost.exe")),
        _ => false,
    }
}
unsafe fn panel(ph: H, action: Action) -> Option<H> {
    let class = wide(native_class(action)?);
    let mut h = 0;
    let mut result = None;
    for _ in 0..16 {
        h = FindWindowExW(0, h, class.as_ptr(), std::ptr::null());
        if h == 0 {
            return result;
        }
        if IsWindowVisible(h) != 0 && uncloaked(h) && trusted(ph, h, action) {
            if result.is_some() {
                return None;
            }
            result = Some(h);
        }
    }
    None
}
unsafe fn work_area(h: H) -> Option<Rect> {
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
    (GetMonitorInfoW(m, &mut mi) != 0).then_some(mi.work)
}
fn aligned_panel(source: Rect, target: Rect, r: Rect) -> Option<Rect> {
    if !r.inside(source) || r.w() > target.w() || r.h() > target.h() {
        return None;
    }
    if (source.right - r.right) > source.w() / 8 || (source.bottom - r.bottom) > source.h() / 8 {
        return None;
    }
    let right = (target.right - (source.right - r.right)).max(target.left + r.w());
    let bottom = (target.bottom - (source.bottom - r.bottom)).max(target.top + r.h());
    Some(Rect {
        left: right - r.w(),
        right,
        top: bottom - r.h(),
        bottom,
    })
}
unsafe fn place(h: H, r: Rect) -> bool {
    // ASYNCWINDOWPOS | NOOWNERZORDER | NOACTIVATE | NOZORDER | NOSIZE
    SetWindowPos(h, 0, r.left, r.top, 0, 0, 0x4215) != 0
}
unsafe fn toggle_clock(bar: H, closing: Option<H>) -> bool {
    let Some((_co, a)) = open_automation() else {
        return false;
    };
    for e in a.elements(bar) {
        if pid(&e) == Some(process_of(bar))
            && element_bounds(&e)
                .zip(wrect(bar))
                .is_some_and(|(r, b)| is_clock(&get_text(&e, 30), r, b))
            && get_text(&e, 29) == "SystemTrayIcon"
            && enabled(&e)
        {
            return closing.is_none_or(|h| visible_shell(h)) && try_action(&e);
        }
    }
    false
}

const PANELS: [Action; 3] = [Action::Overflow, Action::Language, Action::Quick];
unsafe fn visible_shell(h: H) -> bool {
    IsWindowVisible(h) != 0 && uncloaked(h)
}
unsafe fn notification_center() -> Option<(H, H)> {
    let mut buf = [0u16; 512];
    let n = GetWindowsDirectoryW(buf.as_mut_ptr(), 512) as usize;
    if n == 0 || n >= buf.len() {
        return None;
    }
    let path = format!(
        "{}\\SystemApps\\ShellExperienceHost_cw5n1h2txyewy\\ShellExperienceHost.exe",
        String::from_utf16_lossy(&buf[..n])
    );
    let mut h = 0;
    for _ in 0..32 {
        h = FindWindowExW(
            0,
            h,
            wide("Windows.UI.Core.CoreWindow").as_ptr(),
            std::ptr::null(),
        );
        if h == 0 {
            return None;
        }
        if !visible_shell(h) || !image_name(process_of(h)).eq_ignore_ascii_case(&path) {
            continue;
        }
        let Some(r) = wrect(h) else { continue };
        let Some(work) = work_area(h) else { continue };
        if r.right != work.right || r.bottom != work.bottom {
            continue;
        }
        let (_co, a) = open_automation()?;
        if !a
            .elements(h)
            .iter()
            .take(12)
            .any(|e| get_text(e, 29) == "NotificationCenterGrid")
        {
            continue;
        }
        let (ph, _, _) = primary()?;
        let mut bars = vec![ph];
        EnumWindows(enum_secondary, &mut bars as *mut _ as H);
        let bar = bars.into_iter().find(|&v| {
            MonitorFromWindow(v, 0) == MonitorFromWindow(h, 0) && process_of(v) == process_of(ph)
        })?;
        return Some((h, bar));
    }
    None
}
unsafe fn wait_hidden(win: H) -> bool {
    let start = Instant::now();
    while visible_shell(win) && start.elapsed() < Duration::from_millis(650) {
        std::thread::sleep(Duration::from_millis(8));
    }
    !visible_shell(win)
}
// Close with the corresponding taskbar toggle. Do not send WM_CLOSE to a
// system window or modify the desktop-spanning input dismissal layer.
unsafe fn prepare(ph: H, requested: Action, bar: H) -> bool {
    if let Some((win, owner)) = notification_center() {
        if visible_shell(win) {
            toggle_clock(owner, Some(win));
            if !wait_hidden(win) {
                return false;
            }
        }
    }
    for action in PANELS {
        let Some(h) = panel(ph, action) else { continue };
        let Some((_co, a)) = open_automation() else {
            return false;
        };
        let Some((_, buttons)) = wrect(ph).and_then(|r| read_bar(&a, ph, r)) else {
            return false;
        };
        let Some(button) = buttons.iter().find(|b| b.action == action) else {
            return false;
        };
        if panel(ph, action) != Some(h) {
            continue;
        }
        let same = action == requested && MonitorFromWindow(h, 0) == MonitorFromWindow(bar, 0);
        resolved(ph, button, |e| mirrored_action(ph, button, e));
        if !wait_hidden(h) || same {
            return false;
        }
    }
    true
}
unsafe fn follow(
    ph: H,
    bar: H,
    action: Action,
    from: Rect,
    to: Rect,
    failed: &AtomicBool,
    events: &ShellEvents,
) -> Option<H> {
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(650) && !failed.load(Ordering::Acquire) {
        if let Some(h) = panel(ph, action) {
            let r = wrect(h)?;
            if r.inside(to) {
                return Some(h);
            }
            if let Some(dst) = aligned_panel(from, to, r) {
                if cls(bar) != "Shell_SecondaryTrayWnd"
                    || process_of(bar) != process_of(ph)
                    || work_area(bar) != Some(to)
                {
                    return None;
                }
                // Begin tracking at Invoke, not on a later foreground transition.
                // Limit the operation to the one authenticated, newly visible window.
                let moved_at = Instant::now();
                #[cfg(feature = "pointer-test")]
                trace(format_args!("place {action:?} {r:?}"));
                if !visible_shell(h) || !trusted(ph, h, action) || !place(h, dst) {
                    return None;
                }
                let mut retried = false;
                let mut confirmed = None;
                while moved_at.elapsed() < Duration::from_millis(170) {
                    if !visible_shell(h) || cls(h) != native_class(action)? {
                        return None;
                    }
                    let actual = wrect(h)?;
                    if actual.inside(to) {
                        if confirmed.is_none() {
                            #[cfg(test)]
                            println!(
                                "position {action:?} visible to target {:?}, since start {:?}",
                                moved_at.elapsed(),
                                start.elapsed()
                            );
                            #[cfg(feature = "pointer-test")]
                            trace(format_args!("arrived {action:?} {:?}", moved_at.elapsed()));
                            confirmed = Some(Instant::now());
                        }
                        if confirmed.is_some_and(|t| t.elapsed() >= Duration::from_millis(58)) {
                            return Some(h);
                        }
                    } else if actual == r
                        && !retried
                        && moved_at.elapsed() > Duration::from_millis(36)
                        && trusted(ph, h, action)
                        && work_area(bar) == Some(to)
                    {
                        retried = true;
                        confirmed = None;
                        place(h, dst);
                    }
                    events.wait(if confirmed.is_some() { 7 } else { 1 });
                }
                return None;
            }
        }
        events.wait(if start.elapsed().as_millis() < 150 {
            1
        } else {
            6
        });
    }
    None
}
unsafe fn route(ph: H, b: &Button, bar: H) -> Option<H> {
    if cls(bar) != "Shell_SecondaryTrayWnd"
        || process_of(bar) != process_of(ph)
        || !prepare(ph, b.action, bar)
    {
        return None;
    }
    let from = work_area(ph)?;
    let to = work_area(bar)?;
    if b.action == Action::Shell || from == to {
        invoke(ph, b);
        return None;
    }
    let mut result = None;
    resolved(ph, b, |e| {
        if panel(ph, b.action).is_some() {
            return false;
        }
        let failed = AtomicBool::new(false);
        std::thread::scope(|s| {
            let (send, recv) = std::sync::mpsc::sync_channel(0);
            let stop = &failed;
            let watcher = s.spawn(move || {
                let events = ShellEvents::new(event_source(ph, b.action), false);
                send.send(()).ok()?;
                follow(ph, bar, b.action, from, to, stop, &events)
            });
            if recv.recv().is_err() {
                return false;
            }
            let ok = mirrored_action(ph, b, e);
            failed.store(!ok, Ordering::Release);
            result = watcher.join().ok().flatten();
            ok
        })
    });
    result
}

// Explorer also treats a UIA Invoke like keyboard focus and may create a
// second XAML tooltip at the original button ~0.8 s later. Do not touch the
// input dismissal surface, existing popups or the user's real pointer hover.
#[link(name = "user32")]
extern "system" {
    fn GetWindowLongW(h: H, index: i32) -> i32;
    fn ShowWindowAsync(h: H, state: i32) -> B;
}
static TIP_EPOCH: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
// While the control center is active the popup can be unowned.
// Require the original taskbar's thread as well as process in that case.
unsafe fn tray_host(ph: H, h: H) -> bool {
    let owner = GetWindow(h, 4);
    let thread = GetWindowThreadProcessId(ph, null_mut());
    process_of(h) == process_of(ph)
        && thread != 0
        && (owner == ph || (owner == 0 && GetWindowThreadProcessId(h, null_mut()) == thread))
}
unsafe fn source_popups(ph: H) -> Vec<H> {
    let mut h = 0;
    let mut list = vec![];
    let c = wide("Xaml_WindowedPopupClass");
    for _ in 0..32 {
        h = FindWindowExW(0, h, c.as_ptr(), std::ptr::null());
        if h == 0 {
            break;
        }
        if tray_host(ph, h) && visible_shell(h) {
            list.push(h)
        }
    }
    list
}
fn near_source_tip(r: Rect, anchor: Rect) -> bool {
    let gap = anchor.top - r.bottom;
    r.w() > 0
        && r.h() > 0
        && r.h() <= anchor.h() * 7
        && gap >= 0
        && gap <= anchor.h() / 2
        && r.left <= anchor.right
        && r.right >= anchor.left
}
// A passive XAML popup anchored at the invoked icon, in the measured
// tooltip interval. Any ambiguity goes through the full UIA check.
fn passive_tip(bounds: Rect, anchor: Rect, ms: u128, ex: i32) -> bool {
    let center = bounds.left + bounds.w() / 2;
    let gap = anchor.top - bounds.bottom;
    let pad = (anchor.h() / 12).max(1);
    (550..=1350).contains(&ms)
        && (ex & 0x08200000) == 0x08200000
        && near_source_tip(bounds, anchor)
        && (gap - pad).abs() <= 1
        && bounds.h() >= anchor.h() * 2 / 3
        && bounds.w() >= anchor.w()
        && bounds.w() <= anchor.h() * 8
        && center >= anchor.left
        && center < anchor.right
}
unsafe fn away_from_source(bar: Rect) -> bool {
    let mut pt = Point::default();
    GetCursorPos(&mut pt) != 0 && !bar.contains(pt.x, pt.y)
}
unsafe fn mirrored_action(ph: H, b: &Button, e: &Com) -> bool {
    let epoch = TIP_EPOCH.fetch_add(1, Ordering::AcqRel).wrapping_add(1);
    let Some(bar) = wrect(ph) else { return false };
    if b.action == Action::Shell || !away_from_source(bar) {
        return try_action(e);
    }
    let old = source_popups(ph);
    let anchor = b.rect;
    let (send, recv) = std::sync::mpsc::sync_channel(0);
    std::thread::spawn(move || {
        let events = ShellEvents::new(process_of(ph), true);
        let automation = open_automation();
        if send.send(()).is_err() {
            return;
        }
        let Some((_co, a)) = automation else { return };
        let start = Instant::now();
        let live = || {
            TIP_EPOCH.load(Ordering::Acquire) == epoch
                && away_from_source(bar)
                && wrect(ph) == Some(bar)
        };
        while live() && start.elapsed() < Duration::from_millis(1850) {
            for h in source_popups(ph) {
                if old.contains(&h) || GetForegroundWindow() == h {
                    continue;
                }
                let Some(bounds) = wrect(h) else { continue };
                if !near_source_tip(bounds, anchor) {
                    continue;
                }
                let ex = GetWindowLongW(h, -20);
                let fast = passive_tip(bounds, anchor, start.elapsed().as_millis(), ex)
                    && GetWindowThreadProcessId(ph, null_mut())
                        == GetWindowThreadProcessId(h, null_mut());
                #[cfg(feature = "pointer-test")]
                trace(format_args!("tip start {bounds:?} ex={ex:x} fast={fast}"));
                let matched = fast
                    || a.elements(h).iter().any(|e| {
                        get_text(e, 30) == "ToolTip"
                            && pid(e) == Some(process_of(ph))
                            && element_bounds(e).is_some_and(|r| near_source_tip(r, anchor))
                    });
                if matched
                    && live()
                    && tray_host(ph, h)
                    && cls(h) == "Xaml_WindowedPopupClass"
                    && wrect(h) == Some(bounds)
                    && GetForegroundWindow() != h
                    && visible_shell(h)
                {
                    if ShowWindowAsync(h, SW_HIDE) != 0 {
                        #[cfg(feature = "pointer-test")]
                        trace(format_args!("tip hide"));
                        return;
                    }
                }
            }
            events.wait(
                if (760..=1060).contains(&start.elapsed().as_millis())
                    && !source_popups(ph).is_empty()
                {
                    1
                } else {
                    32
                },
            );
        }
    });
    let _ = recv.recv();
    let ok = try_action(e);
    if !ok {
        let _ = TIP_EPOCH.compare_exchange(
            epoch,
            epoch.wrapping_add(1),
            Ordering::AcqRel,
            Ordering::Acquire,
        );
    }
    ok
}
