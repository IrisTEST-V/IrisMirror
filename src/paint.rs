struct Hover {
    last_repair: Option<Instant>,
    current: Option<Button>,
    previous: Option<Rect>,
    down: Option<Rect>,
    at: Instant,
    tip: H,
    tip_shown: bool,
    tracking: bool,
    popup: bool,
    panel: H,
    active: Option<Action>,
    serial: usize,
    expanded: bool,
    angle_from: f32,
    turn: Instant,
    animate: bool,
}
impl Hover {
    fn new() -> Self {
        Self {
            last_repair: None,
            current: None,
            previous: None,
            down: None,
            at: Instant::now(),
            tip: 0,
            tip_shown: false,
            tracking: false,
            popup: false,
            panel: 0,
            active: None,
            serial: 0,
            expanded: false,
            angle_from: 0.0,
            turn: Instant::now() - Duration::from_secs(1),
            animate: true,
        }
    }
}
struct Overlay {
    window: H,
    bar: H,
    frame: Arc<Frame>,
    dst: Rect,
    shown: bool,
    hover: Hover,
}
// Reinsert immediately above the owner only if the taskbar itself covers us.
// Do not raise the owner or compete with the input dismissal surface.
unsafe fn check_owner_order(o: &mut Overlay) {
    if !o.shown
        || o.hover
            .last_repair
            .is_some_and(|t| t.elapsed() < Duration::from_millis(100))
    {
        return;
    }
    let r = o.dst;
    let top = |x| {
        GetAncestor(
            WindowFromPoint(Point {
                x,
                y: r.top + r.h() / 2,
            }),
            2,
        )
    };
    if top(r.left + r.w() / 2) != o.bar
        || top(r.left + r.h() / 3) != o.bar
        || GetWindow(o.window, 4) != o.bar
        || !visible_shell(o.window)
        || !visible_shell(o.bar)
        || !wrect(o.bar).is_some_and(|br| r.inside(br) && !is_fullscreen(o.bar, br))
        || wrect(o.window) != Some(r)
    {
        return;
    }
    let prev = GetWindow(o.bar, 3);
    if prev == o.window {
        return;
    }
    o.hover.last_repair = Some(Instant::now());
    // NOSIZE | NOMOVE | NOACTIVATE | NOOWNERZORDER
    let ok = SetWindowPos(o.window, prev, 0, 0, 0, 0, 0x213);
    #[cfg(feature = "pointer-test")]
    trace(format_args!(
        "repair ok={ok} top={}",
        cls(top(r.left + r.w() / 2))
    ));
    let _ = ok;
}
fn hit(o: &Overlay, x: i32, y: i32) -> Option<Button> {
    let l = &o.frame.layout;
    let (x, y) = map_point(l.src, o.dst, o.dst.left + x, o.dst.top + y)?;
    let mut b = l
        .buttons
        .iter()
        .filter(|b| b.rect.contains(x, y))
        .min_by_key(|b| (x - (b.hit.left + b.hit.right) / 2).abs())
        .filter(|b| b.enabled)?
        .clone();
    b.hit = map_rect(l.src, o.dst, b.hit)?;
    b.rect = map_rect(l.src, o.dst, b.rect)?;
    Some(b)
}
// Bilinear sampling in premultiplied BGRA, restricted to the chevron.
// The cached frame is always the resting orientation.
fn turned(frame: &Frame, r: Rect, x: f32, y: f32, sin: f32, cos: f32) -> [u8; 4] {
    let bounds = frame.layout.src;
    let cx = (r.left + r.right) as f32 * 0.5;
    let cy = (r.top + r.bottom) as f32 * 0.5;
    let sx = cx + cos * (x - cx) + sin * (y - cy) - 0.5;
    let sy = cy - sin * (x - cx) + cos * (y - cy) - 0.5;
    let ix = sx.floor() as i32;
    let iy = sy.floor() as i32;
    let ax = sx - ix as f32;
    let ay = sy - iy as f32;
    let mut p = [0.0; 4];
    for (u, xx) in [(ix, 1.0 - ax), (ix + 1, ax)] {
        for (v, yy) in [(iy, 1.0 - ay), (iy + 1, ay)] {
            if r.contains(u, v) && bounds.contains(u, v) {
                let off = (((v - bounds.top) * bounds.w() + u - bounds.left) * 4) as usize;
                for (c, n) in p.iter_mut().enumerate() {
                    *n += frame.pix[off + c] as f32 * xx * yy;
                }
            }
        }
    }
    let mut out = p.map(|v| v.round() as u8);
    out[3] = out[3].max(1);
    out
}
unsafe fn draw_layer(h: H, frame: &Frame, dst: Rect, hover: &Hover) -> bool {
    let Some(dib) = Dib::new(dst.w(), dst.h()) else {
        return false;
    };
    let output = std::slice::from_raw_parts_mut(dib.bits, dib.len);
    let w = dst.w() as usize;
    let ht = dst.h() as usize;
    let sw = frame.layout.src.w() as usize;
    let sh = frame.layout.src.h() as usize;
    let t = if hover.animate {
        smooth(hover.at.elapsed().as_secs_f32() / 0.12)
    } else {
        1.0
    };
    let radius = (dst.h() as f32 / 12.0).max(3.0);
    let pad = (dst.h() / 12).max(2);
    let inset = |r: Rect| Rect {
        left: r.left,
        top: r.top + pad,
        right: r.right,
        bottom: r.bottom - pad,
    };
    let angle = arrow_fraction(hover) * std::f32::consts::PI;
    let (sin, cos) = angle.sin_cos();
    let arrow = frame
        .layout
        .buttons
        .iter()
        .find(|b| b.action == Action::Overflow)
        .map(|b| b.hit);
    let active = hover
        .active
        .and_then(|action| {
            if action == Action::Shell {
                None
            } else {
                frame.layout.buttons.iter().find(|b| b.action == action)
            }
        })
        .and_then(|b| map_rect(frame.layout.src, dst, b.rect))
        .map(inset);
    for y in 0..ht {
        for x in 0..w {
            let i = ((y * sh / ht) * sw + x * sw / w) * 4;
            let j = (y * w + x) * 4;
            let rotated;
            let sx = frame.layout.src.left + (x * sw / w) as i32;
            let sy = frame.layout.src.top + (y * sh / ht) as i32;
            let px = if let Some(r) = arrow.filter(|r| angle > 0.001 && r.contains(sx, sy)) {
                rotated = turned(frame, r, sx as f32 + 0.5, sy as f32 + 0.5, sin, cos);
                &rotated[..]
            } else {
                &frame.pix[i..i + 4]
            };
            let fx = dst.left as f32 + x as f32 + 0.5;
            let fy = dst.top as f32 + y as f32 + 0.5;
            let mut cover = 0.0f32;
            if let Some(r) = hover.previous {
                cover = cover.max(rounded_coverage(fx, fy, inset(r), radius) * (1.0 - t));
            }
            if let Some(ref b) = hover.current {
                cover = cover.max(rounded_coverage(fx, fy, inset(b.rect), radius) * t);
            }
            let strength = if hover.down.is_some() {
                if frame.dark {
                    10.0
                } else {
                    6.0
                }
            } else if frame.dark {
                // Explorer adds a thin highlight along the top in hover only.
                if y == pad as usize {
                    27.0
                } else {
                    16.0
                }
            } else {
                10.0
            };
            let selected = active.map_or(0.0, |r| {
                rounded_coverage(fx, fy, r, radius) * if frame.dark { 10.0 } else { 6.0 }
            });
            let a = (cover * strength).max(selected).round() as u16;
            let remaining = 255 - u16::from(px[3]);
            for c in 0..3 {
                output[j + c] = (u16::from(px[c])
                    + if frame.dark { a * remaining / 255 } else { 0 })
                .min(255) as u8
            }
            output[j + 3] = (u16::from(px[3]) + a * remaining / 255).min(255) as u8;
        }
    }
    let pt = Point {
        x: dst.left,
        y: dst.top,
    };
    let ss = Size {
        cx: dst.w(),
        cy: dst.h(),
    };
    let origin = Point::default();
    let blend = Blend {
        op: 0,
        flags: 0,
        alpha: 255,
        format: 1,
    };
    UpdateLayeredWindow(h, 0, &pt, &ss, dib.dc, &origin, 0, &blend, 2) != 0
}
unsafe fn show_tip(o: &mut Overlay, frame: &Frame) -> bool {
    let Some(ref button) = o.hover.current else {
        return false;
    };
    if button.label.trim().is_empty() {
        return false;
    }
    let dpi = GetDpiForWindow(o.bar).clamp(96, 240);
    let scale = |v: i32| ((v as i64 * dpi as i64 + 48) / 96) as i32;
    let maxw = scale(320).clamp(150, 720);
    let font = CreateFontW(
        -scale(12),
        0,
        0,
        0,
        400,
        0,
        0,
        0,
        1,
        0,
        0,
        4,
        0,
        wide("Segoe UI").as_ptr(),
    );
    if font == 0 {
        return false;
    }
    let label = wide(&button.label);
    let Some(measure) = Dib::new(maxw, 200) else {
        DeleteObject(font);
        return false;
    };
    let old = SelectObject(measure.dc, font);
    let mut textrect = Rect {
        left: 0,
        top: 0,
        right: maxw - scale(18),
        bottom: 0,
    };
    let flags = 0x10 | 0x800 | 0x400;
    let n = (label.len() - 1) as i32;
    if DrawTextW(measure.dc, label.as_ptr(), n, &mut textrect, flags) <= 0 {
        SelectObject(measure.dc, old);
        DeleteObject(font);
        return false;
    };
    SelectObject(measure.dc, old);
    drop(measure);
    let padx = scale(9);
    let pady = scale(7);
    let w = (textrect.w() + 2 * padx).clamp(scale(60), maxw);
    let ht = (textrect.h() + 2 * pady).clamp(scale(28), 200);
    let Some(dib) = Dib::new(w, ht) else {
        DeleteObject(font);
        return false;
    };
    let pixels = std::slice::from_raw_parts_mut(dib.bits, dib.len);
    let tiprect = Rect {
        left: 0,
        top: 0,
        right: w,
        bottom: ht,
    };
    let radius = scale(4) as f32;
    let inner = Rect {
        left: 1,
        top: 1,
        right: w - 1,
        bottom: ht - 1,
    };
    let bg = if frame.dark { 41u8 } else { 251u8 };
    let edge = if frame.dark { 59u8 } else { 199u8 };
    for y in 0..ht {
        for x in 0..w {
            let cov = rounded_coverage(x as f32 + 0.5, y as f32 + 0.5, tiprect, radius);
            let ic = rounded_coverage(
                x as f32 + 0.5,
                y as f32 + 0.5,
                inner,
                (radius - 1.0).max(1.0),
            );
            let a = (cov * 240.0).round() as u8;
            let c = (240.0 / 255.0
                * (f32::from(edge) * cov + (f32::from(bg) - f32::from(edge)) * ic))
                .round()
                .clamp(0.0, f32::from(a)) as u8;
            let i = ((y * w + x) * 4) as usize;
            pixels[i..i + 4].copy_from_slice(&[c, c, c, a])
        }
    }
    let Some(mask) = Dib::new(w, ht) else {
        DeleteObject(font);
        return false;
    };
    let old = SelectObject(mask.dc, font);
    SetBkMode(mask.dc, 1);
    SetTextColor(mask.dc, 0x00ffffff);
    let mut r = Rect {
        left: padx,
        top: pady,
        right: w - padx,
        bottom: ht - pady,
    };
    DrawTextW(mask.dc, label.as_ptr(), n, &mut r, 0x10 | 0x800);
    SelectObject(mask.dc, old);
    DeleteObject(font);
    GdiFlush();
    let coverage = std::slice::from_raw_parts(mask.bits, mask.len);
    for (p, g) in pixels.chunks_exact_mut(4).zip(coverage.chunks_exact(4)) {
        let alpha = g[1] as u32;
        let ink = if frame.dark { 255 } else { 32 };
        for (i, c) in p.iter_mut().enumerate() {
            *c =
                ((*c as u32 * (255 - alpha) + if i == 3 { 255 * alpha } else { ink * alpha } + 127)
                    / 255) as u8;
        }
    }
    let Some(mon) = monitor_rect(o.bar) else {
        return false;
    };
    let x = ((button.hit.left + button.hit.right - w) / 2)
        .clamp(mon.left + 2, (mon.right - w - 2).max(mon.left + 2));
    let y = (o.dst.top - ht - scale(12)).max(mon.top + 2);
    if o.hover.tip == 0 {
        o.hover.tip = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_LAYERED | WS_EX_TRANSPARENT,
            wide("IrisTrayMirrorTooltipV1").as_ptr(),
            wide("IrisTrayMirror Tooltip").as_ptr(),
            WS_POPUP,
            x,
            y,
            w,
            ht,
            0,
            0,
            GetModuleHandleW(std::ptr::null()),
            null_mut(),
        );
    }
    if o.hover.tip == 0 {
        return false;
    }
    let pt = Point { x, y };
    let size = Size { cx: w, cy: ht };
    let origin = Point::default();
    let blend = Blend {
        op: 0,
        flags: 0,
        alpha: 255,
        format: 1,
    };
    if UpdateLayeredWindow(o.hover.tip, 0, &pt, &size, dib.dc, &origin, 0, &blend, 2) == 0 {
        return false;
    }
    SetWindowPos(
        o.hover.tip,
        HWND_TOPMOST,
        x,
        y,
        w,
        ht,
        SWP_NOACTIVATE | SWP_SHOWWINDOW,
    );
    ShowWindow(o.hover.tip, SW_SHOWNOACTIVATE);
    true
}
unsafe fn hide_tip(o: &mut Overlay) {
    if o.hover.tip != 0 {
        ShowWindow(o.hover.tip, SW_HIDE);
    }
    o.hover.tip_shown = false;
}
thread_local! {static OVERLAYS:RefCell<Vec<Overlay>>=RefCell::new(Vec::new());}

// One action in flight. Coalesce only further requests that have not yet
// started; an old completion may not erase the next button's hover.
struct Job {
    window: H,
    ph: H,
    bar: H,
    button: Button,
    serial: usize,
    at: Instant,
}
static JOBS: Mutex<(bool, Option<Job>)> = Mutex::new((false, None));
static CLICK_BUSY: AtomicBool = AtomicBool::new(false);
unsafe fn enqueue(job: Job) {
    let mut q = JOBS.lock().unwrap();
    if let Some(old) = q.1.replace(job) {
        PostMessageW(old.window, 0x8002, old.serial, 0);
    }
    if q.0 {
        return;
    }
    q.0 = true;
    CLICK_BUSY.store(true, Ordering::Release);
    drop(q);
    std::thread::spawn(|| loop {
        let job = {
            let mut q = JOBS.lock().unwrap();
            match q.1.take() {
                Some(job) => job,
                None => {
                    q.0 = false;
                    CLICK_BUSY.store(false, Ordering::Release);
                    return;
                }
            }
        };
        let win = if job.at.elapsed() < Duration::from_secs(1)
            && IsWindowVisible(job.window) != 0
            && GetWindow(job.window, 4) == job.bar
        {
            route(job.ph, &job.button, job.bar).unwrap_or(0)
        } else {
            0
        };
        REFRESH.store(true, Ordering::Release);
        PostMessageW(job.window, 0x8002, job.serial, win);
    });
}
fn arrow_fraction(hover: &Hover) -> f32 {
    let end = if hover.expanded { 1.0 } else { 0.0 };
    hover.angle_from + (end - hover.angle_from) * smooth(hover.turn.elapsed().as_secs_f32() / 0.18)
}
unsafe fn expand(o: &mut Overlay, open: bool) {
    if open == o.hover.expanded {
        return;
    }
    let mut motion = 1;
    SystemParametersInfoW(0x1042, 0, &mut motion, 0);
    o.hover.angle_from = if motion != 0 {
        arrow_fraction(&o.hover)
    } else if open {
        1.0
    } else {
        0.0
    };
    o.hover.expanded = open;
    o.hover.turn = Instant::now();
    SetTimer(o.window, 3, 16, null_mut());
}
unsafe fn sync_popup(o: &mut Overlay) {
    if !o.shown {
        KillTimer(o.window, 3);
        return;
    }
    let win = o.hover.panel;
    if win != 0
        && (!visible_shell(win)
            || Some(cls(win).as_str()) != o.hover.active.and_then(native_class)
            || MonitorFromWindow(win, 0) != MonitorFromWindow(o.bar, 0))
    {
        o.hover.panel = 0;
        o.hover.active = None;
        expand(o, false);
        render(o);
    }
    // Shell can capture the mouse or cover the bar with its language dismiss
    // surface. Read the pointer only for visual feedback, never relay input.
    if o.hover.down.is_none() {
        let mut p = Point::default();
        if GetCursorPos(&mut p) != 0 {
            pointer_feedback(o, p);
        }
    }
    if o.hover.turn.elapsed() < Duration::from_millis(205) {
        render(o);
    } else if o.hover.panel != 0 || o.hover.popup {
        SetTimer(o.window, 3, 32, null_mut());
    } else {
        render(o);
        KillTimer(o.window, 3);
    }
}
unsafe fn pointer_feedback(o: &mut Overlay, p: Point) {
    let b = if o.dst.contains(p.x, p.y) {
        let top = GetAncestor(WindowFromPoint(p), 2);
        if top == o.window || top == o.bar || cls(top) == "Shell_InputSwitchDismissOverlay" {
            hit(o, p.x - o.dst.left, p.y - o.dst.top)
        } else {
            None
        }
    } else {
        None
    };
    change(o, b);
}

unsafe fn render(o: &mut Overlay) {
    if o.shown {
        draw_layer(o.window, &o.frame, o.dst, &o.hover);
    }
}
unsafe fn change(o: &mut Overlay, b: Option<Button>) {
    if o.hover.current == b {
        return;
    }
    hide_tip(o);
    let same = o.hover.current.as_ref().map(|b| b.rect) == b.as_ref().map(|b| b.rect);
    o.hover.previous = if same {
        None
    } else {
        o.hover.current.as_ref().map(|b| b.rect)
    };
    o.hover.current = b;
    o.hover.at = Instant::now();
    let mut animate = 1;
    SystemParametersInfoW(0x1042, 0, &mut animate, 0);
    o.hover.animate = !same && animate != 0 && o.hover.down.is_none();
    SetTimer(o.window, 2, 16, null_mut());
    render(o);
}
unsafe fn tick(o: &mut Overlay) {
    if !o.shown {
        KillTimer(o.window, 2);
        return;
    }
    let t = o.hover.at.elapsed().as_millis();
    if o.hover.animate {
        render(o);
        if t >= 120 {
            o.hover.animate = false;
            o.hover.previous = None;
        }
    }
    if t < 120 {
        return;
    }
    if o.hover.down.is_some() || o.hover.current.is_none() || o.hover.panel != 0 || o.hover.popup {
        KillTimer(o.window, 2);
        return;
    }
    if t < 550 {
        SetTimer(o.window, 2, (550 - t) as U, null_mut());
        return;
    }
    KillTimer(o.window, 2);
    let f = o.frame.clone();
    o.hover.tip_shown = show_tip(o, &f);
}
unsafe fn cancel(o: &mut Overlay) {
    o.hover.down = None;
    hide_tip(o);
    o.hover.current = None;
    o.hover.previous = None;
    o.hover.tracking = false;
    KillTimer(o.window, 2);
    if GetCapture() == o.window {
        ReleaseCapture();
    }
    render(o);
}
unsafe fn hide(o: &mut Overlay) {
    if o.shown {
        o.shown = false;
        KillTimer(o.window, 3);
        o.hover.popup = false;
        o.hover.panel = 0;
        o.hover.active = None;
        o.hover.expanded = false;
        o.hover.angle_from = 0.0;
        o.hover.serial = o.hover.serial.wrapping_add(1);
        cancel(o);
        ShowWindow(o.window, SW_HIDE);
    }
}
unsafe fn drop_overlay(o: &mut Overlay) {
    hide(o);
    if o.hover.tip != 0 {
        DestroyWindow(o.hover.tip);
    }
    DestroyWindow(o.window);
}
unsafe fn with_overlay<T>(h: H, fun: impl FnOnce(&mut Overlay) -> T) -> Option<T> {
    OVERLAYS.with(|cell| {
        let mut os = cell.try_borrow_mut().ok()?;
        Some(fun(os.iter_mut().find(|o| o.window == h && o.shown)?))
    })
}
unsafe extern "system" fn wndproc(h: H, msg: U, w: usize, l: H) -> H {
    let x = (l as u16 as i16) as i32;
    let y = ((l >> 16) as u16 as i16) as i32;
    #[cfg(feature = "pointer-test")]
    if matches!(msg, WM_LBUTTONDOWN | WM_LBUTTONUP | 0x215 | 0x1f) {
        pointer_event(h, msg, x, y);
    }
    match msg {
        0x0006 | 0x0047 | 0x001c => {
            PostMessageW(h, 0x8003, 0, 0);
            return DefWindowProcW(h, msg, w, l);
        }
        0x8003 => {
            with_overlay(h, |o| check_owner_order(o));
        }
        WM_MOUSEACTIVATE => return 3,
        WM_MOUSEMOVE => {
            with_overlay(h, |o| {
                if !o.hover.tracking {
                    let mut t = TrackMouse {
                        size: std::mem::size_of::<TrackMouse>() as U,
                        flags: 2,
                        hwnd: h,
                        hover_time: 0,
                    };
                    o.hover.tracking = TrackMouseEvent(&mut t) != 0;
                }
                let b = hit(o, x, y).filter(|b| o.hover.down.is_none_or(|r| r == b.rect));
                change(o, b);
            });
        }
        WM_MOUSELEAVE => {
            with_overlay(h, |o| {
                o.hover.tracking = false;
                if o.hover.down.is_some() && GetCapture() != h {
                    cancel(o);
                    return;
                }
                change(o, None);
            });
        }
        WM_TIMER if w == 3 => {
            with_overlay(h, |o| sync_popup(o));
        }
        WM_TIMER if w == 2 => {
            with_overlay(h, |o| tick(o));
        }
        WM_LBUTTONDOWN => {
            with_overlay(h, |o| {
                let Some(b) = hit(o, x, y) else { return };
                SetCapture(h);
                hide_tip(o);
                o.hover.down = Some(b.rect);
                o.hover.current = Some(b);
                o.hover.previous = None;
                o.hover.animate = false;
                KillTimer(h, 2);
                render(o);
            });
        }
        0x215 | 0x1f => {
            with_overlay(h, |o| {
                if o.hover.down.is_some() {
                    cancel(o)
                }
            });
        }
        WM_LBUTTONUP => {
            let job = with_overlay(h, |o| {
                let down = o.hover.down.take()?;
                if GetCapture() == h {
                    ReleaseCapture();
                }
                let Some(b) = hit(o, x, y).filter(|b| b.rect == down) else {
                    cancel(o);
                    return None;
                };
                o.hover.popup = true;
                o.hover.serial = o.hover.serial.wrapping_add(1);
                o.hover.panel = 0;
                let opening = b.action == Action::Overflow && !o.hover.expanded;
                expand(o, opening);
                o.hover.active = Some(b.action);
                SetTimer(h, 3, 16, null_mut());
                o.hover.current = Some(b.clone());
                render(o);
                let source = o
                    .frame
                    .layout
                    .buttons
                    .iter()
                    .find(|s| map_rect(o.frame.layout.src, o.dst, s.hit) == Some(b.hit))?;
                Some(Job {
                    window: h,
                    ph: o.frame.layout.ph,
                    button: source.clone(),
                    bar: o.bar,
                    serial: o.hover.serial,
                    at: Instant::now(),
                })
            })
            .flatten();
            if let Some(job) = job {
                enqueue(job);
            }
        }
        0x8002 => {
            with_overlay(h, |o| {
                if w != o.hover.serial {
                    return;
                }
                o.hover.popup = false;
                o.hover.panel = l;
                if l == 0 {
                    o.hover.active = None;
                }
                expand(o, l != 0 && o.hover.active == Some(Action::Overflow));
                sync_popup(o);
                render(o);
            });
        }
        WM_CLOSE | WM_DESTROY => {}
        _ => return DefWindowProcW(h, msg, w, l),
    }
    0
}
