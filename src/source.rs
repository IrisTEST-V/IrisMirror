// The only producer of UIA geometry and pixels. A published scene is immutable:
// a click, a hit region and a glyph always belong to the same layout.
use std::sync::Arc;
#[link(name = "user32")]
extern "system" {
    fn GetDC(h: H) -> H;
    fn ReleaseDC(h: H, dc: H) -> i32;
    fn GetWindow(h: H, cmd: U) -> H;
    fn SetCapture(h: H) -> H;
    fn GetCapture() -> H;
    fn ReleaseCapture() -> B;
    fn SystemParametersInfoW(action: U, u: U, p: *mut B, flags: U) -> B;
    fn PostMessageW(h: H, m: U, w: usize, l: H) -> B;
}
#[link(name = "gdi32")]
extern "system" {
    fn BitBlt(d: H, x: i32, y: i32, w: i32, h: i32, s: H, sx: i32, sy: i32, op: U) -> i32;
    fn GdiFlush() -> i32;
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Action {
    Shell,
    Overflow,
    Language,
    Quick,
}
#[derive(Clone, PartialEq, Eq)]
struct Button {
    rect: Rect,
    hit: Rect,
    label: String,
    class: String,
    id: String,
    action: Action,
    enabled: bool,
}
#[derive(Clone, PartialEq, Eq)]
struct Layout {
    ph: H,
    bar: Rect,
    tray: Rect,
    src: Rect,
    buttons: Vec<Button>,
    targets: Vec<(H, Rect, i32)>,
}
struct Frame {
    layout: Layout,
    pix: Vec<u8>,
    dark: bool,
}
static SCENE: Mutex<Option<Arc<Frame>>> = Mutex::new(None);
static REFRESH: AtomicBool = AtomicBool::new(false);
unsafe fn enabled(e: &Com) -> bool {
    // IUIAutomationElement::get_CurrentIsEnabled (UIAutomationClient.h)
    let f: unsafe extern "system" fn(*mut c_void, *mut B) -> i32 =
        std::mem::transmute(method(e.0, 28));
    let mut v = 0;
    f(e.0, &mut v) >= 0 && v != 0
}
fn is_clock(class: &str, hit: Rect, bar: Rect) -> bool {
    // Explorer changes the clock class when the separate bell is absent.
    matches!(class, "SystemTray.OmniButton" | "SystemTray.OmniButtonLeft")
        && hit.inside(bar)
        && hit.h() >= bar.h() / 2
        && bar.right - hit.right <= bar.h() * 2
}
unsafe fn read_bar(a: &Automation, h: H, bar: Rect) -> Option<(Rect, Vec<Button>)> {
    let mut id = 0;
    GetWindowThreadProcessId(h, &mut id);
    let mut buttons = vec![];
    let mut clock = None;
    for e in a.elements(h) {
        let Some(hit) = element_bounds(&e) else {
            continue;
        };
        if !hit.inside(bar)
            || hit.left < bar.right - bar.w() / 3
            || hit.h() < bar.h() / 2
            || pid(&e) != Some(id)
        {
            continue;
        }
        let class = get_text(&e, 30);
        let aid = get_text(&e, 29);
        if !class.starts_with("SystemTray.")
            || !matches!(aid.as_str(), "NotifyItemIcon" | "SystemTrayIcon")
        {
            continue;
        }
        if aid == "SystemTrayIcon" && is_clock(&class, hit, bar) {
            clock = Some(hit);
            continue;
        }
        let help = get_text(&e, 31);
        let label = if help.trim().is_empty() {
            get_text(&e, 23)
        } else {
            help
        };
        let action = match class.as_str() {
            "SystemTray.NormalButton" if aid == "SystemTrayIcon" && overflow_name(&label) => {
                Action::Overflow
            }
            "SystemTray.AccentButton" | "SystemTray.OmniButtonRight" => Action::Quick,
            "SystemTray.NormalButton"
                if aid == "SystemTrayIcon"
                    && (label.to_lowercase().contains("метод ввода")
                        || label.to_lowercase().contains("input method")
                        || hit.w() * 5 > bar.h() * 4) =>
            {
                Action::Language
            }
            _ => Action::Shell,
        };
        buttons.push(Button {
            hit,
            rect: hit,
            label,
            id: aid,
            class,
            action,
            enabled: enabled(&e),
        });
    }
    let clock = clock?;
    buttons.retain(|b| b.hit.right <= clock.left);
    buttons.sort_by_key(|b| b.hit.left);
    let pad = (bar.h() / 12).max(1);
    if let (Some(first), Some(last)) = (
        buttons.iter().find(|b| b.action == Action::Quick),
        buttons.iter().rev().find(|b| b.action == Action::Quick),
    ) {
        let group = Rect {
            left: first.hit.left - pad,
            right: (last.hit.right + pad).min(clock.left),
            ..first.hit
        };
        for b in buttons.iter_mut().filter(|b| b.action == Action::Quick) {
            b.rect = group;
        }
    }
    Some((clock, buttons))
}
unsafe fn survey(a: &Automation, ph: H, bar: Rect, tray: Rect) -> Option<Layout> {
    let (clock, mut buttons) = read_bar(a, ph, bar)?;
    buttons.retain(|b| b.hit.left >= tray.left - bar.h() / 12);
    let src = Rect {
        left: buttons.first()?.rect.left,
        right: clock.left,
        ..bar
    };
    if !src.inside(bar)
        || src.w() > bar.w() / 3
        || buttons
            .iter()
            .any(|b| !b.rect.inside(src) || !b.hit.inside(src))
    {
        return None;
    }
    let targets = read_targets(a)?;
    Some(Layout {
        ph,
        bar,
        tray,
        src,
        buttons,
        targets,
    })
}
unsafe fn clear_source(l: &Layout) -> bool {
    let s = l.src;
    let mut pos = Point::default();
    if GetCursorPos(&mut pos) == 0
        || l.tray.contains(pos.x, pos.y)
        || s.contains(pos.x, pos.y)
        || is_fullscreen(l.ph, l.bar)
    {
        return false;
    }
    for x in (s.left..s.right)
        .step_by((s.h() / 4).max(1) as usize)
        .chain([s.right - 1])
    {
        for y in [s.top + s.h() / 4, s.top + s.h() / 2, s.top + 3 * s.h() / 4] {
            if GetAncestor(WindowFromPoint(Point { x, y }), 2) != l.ph {
                return false;
            }
        }
    }
    true
}
fn decode(raw: &[u8], l: &Layout) -> Option<(Vec<u8>, bool)> {
    let s = l.src;
    let w = s.w() as usize;
    let h = s.h() as usize;
    if h < 20 || raw.len() != w * h * 4 {
        return None;
    }
    let at = |x: usize, y: usize| {
        let i = (y * w + x) * 4;
        [raw[i], raw[i + 1], raw[i + 2]]
    };
    let mut pix = vec![0; raw.len()];
    let mut sum = 0u64;
    let mut suspicious = 0;
    for x in 0..w {
        let a = at(x, h / 5);
        let b = at(x, h - 1 - h / 5);
        let rim = at(x, h / 20);
        sum += a.iter().map(|&v| v as u64).sum::<u64>();
        // The keyboard focus outline can persist after Invoke. Its bright or
        // dark horizontal edges are OUTSIDE the retained central band.
        // Count only a low-contrast state wash in the interior, not an
        // extreme rim outlier. Vertical strokes cancel via the column
        // background and are also excluded at button boundaries.
        let top_delta = (0..3).map(|c| a[c].abs_diff(rim[c])).min().unwrap();
        let lower = at(x, h - 1 - h / 20);
        let bottom_delta = (0..3).map(|c| b[c].abs_diff(lower[c])).min().unwrap();
        let outline = top_delta >= 48 || bottom_delta >= 48;
        // A persistent focus wash left by Invoke has the same signed shift
        // above and below the glyph. Both samples are inside the wash: the
        // column matte below subtracts it. Reject asymmetric contamination.
        let uniform = (0..3).all(|c| {
            let top = a[c] as i16 - rim[c] as i16;
            let bottom = b[c] as i16 - lower[c] as i16;
            (top - bottom).abs() <= 6
                && top.abs().max(bottom.abs()) <= 32
                && a[c].abs_diff(b[c]) <= 6
        });
        if !outline && (top_delta >= 6 || bottom_delta >= 6) && !uniform {
            suspicious += 1
        }
        for y in 0..h {
            let i = (y * w + x) * 4;
            pix[i + 3] = 1;
            if y < h / 4 || y >= h - h / 4 {
                continue;
            }
            let bg = std::array::from_fn(|c| {
                ((a[c] as usize * (h - 1 - h / 5 - y) + b[c] as usize * (y - h / 5))
                    / (h - 1 - 2 * (h / 5))) as u8
            });
            let p = debackground(at(x, y), bg);
            pix[i..i + 4].copy_from_slice(&p);
        }
    }
    if suspicious > w / 12 {
        return None;
    }
    for button in &l.buttons {
        let mut count = 0;
        for x in button.hit.left..button.hit.right {
            for y in h / 4..h - h / 4 {
                if pix[(y * w + (x - s.left) as usize) * 4 + 3] > 35 {
                    count += 1;
                }
            }
        }
        let min = if button.action == Action::Overflow {
            (button.hit.w() * s.h() / 90).max(5) as usize
        } else {
            4
        };
        if count < min || count > button.hit.w() as usize * h / 3 {
            return None;
        }
    }
    Some((pix, sum < 384 * w as u64))
}
unsafe fn capture(l: &Layout) -> Option<(Vec<u8>, bool)> {
    if !clear_source(l)
        || CLICK_BUSY.load(Ordering::Acquire)
        || panel(l.ph, Action::Overflow).is_some()
    {
        return None;
    }
    let s = l.src;
    let dib = Dib::new(s.w(), s.h())?;
    let dc = GetDC(0);
    if dc == 0 {
        return None;
    }
    let ok = BitBlt(dib.dc, 0, 0, s.w(), s.h(), dc, s.left, s.top, 0xcc0020);
    ReleaseDC(0, dc);
    GdiFlush();
    if ok == 0
        || CLICK_BUSY.load(Ordering::Acquire)
        || panel(l.ph, Action::Overflow).is_some()
        || !clear_source(l)
        || primary() != Some((l.ph, l.bar, l.tray))
    {
        return None;
    }
    decode(std::slice::from_raw_parts(dib.bits, dib.len), l)
}
fn worker(host: H) {
    unsafe {
        let (_co, a) = loop {
            if let Some(pair) = open_automation() {
                break pair;
            }
            std::thread::park_timeout(Duration::from_secs(3));
        };
        let mut layout: Option<Layout> = None;
        let mut scan = Instant::now();
        let mut measured = None;
        let mut recheck = Instant::now();
        let mut ready = Instant::now();
        let mut missing_since: Option<Instant> = None;
        loop {
            if let Some((ph, bar, tray)) = primary() {
                // Clock geometry stays live while a flyout blocks pixel capture.
                // Recheck after the transition, since the two bars animate separately.
                let changed = measured != Some((ph, bar, tray));
                if changed
                    || (Instant::now() >= recheck
                        && (scan > Instant::now()
                            || ready > Instant::now()
                            || CLICK_BUSY.load(Ordering::Acquire)))
                {
                    if let Some(targets) = read_targets(&a) {
                        if primary() != Some((ph, bar, tray)) {
                            continue;
                        }
                        publish_edges(host, ph, tray, &targets);
                        measured = Some((ph, bar, tray));
                        recheck = Instant::now()
                            + Duration::from_millis(if changed { 180 } else { 3000 });
                    }
                }
                // Keep the entire previous scene across Shell's temporary UIA
                // changes. A rotating or empty glyph must never become the source.
                if CLICK_BUSY.load(Ordering::Acquire)
                    || PANELS.iter().any(|&a| panel(ph, a).is_some())
                {
                    ready = Instant::now() + Duration::from_millis(300);
                    scan = ready;
                    std::thread::park_timeout(Duration::from_millis(350));
                    continue;
                }
                if ready > Instant::now() {
                    std::thread::park_timeout(Duration::from_millis(150));
                    continue;
                }
                if scan <= Instant::now()
                    || REFRESH.swap(false, Ordering::Relaxed)
                    || layout
                        .as_ref()
                        .is_none_or(|l| (l.ph, l.bar, l.tray) != (ph, bar, tray))
                {
                    if let Some(new) = survey(&a, ph, bar, tray) {
                        if new
                            .buttons
                            .first()
                            .is_none_or(|b| b.hit.left > tray.left + bar.h() / 6)
                        {
                            std::thread::park_timeout(Duration::from_millis(350));
                            continue;
                        }
                        if new.targets.is_empty() {
                            // A single incomplete enumeration can occur as the
                            // secondary XAML island is being rebuilt. Confirm
                            // absence, but never cover known native controls.
                            if missing_since.get_or_insert_with(Instant::now).elapsed()
                                < Duration::from_millis(450)
                            {
                                std::thread::park_timeout(Duration::from_millis(160));
                                scan = Instant::now();
                                continue;
                            }
                            *SCENE.lock().unwrap() = None;
                        } else {
                            missing_since = None;
                        }
                        if primary() == Some((ph, bar, tray)) {
                            publish_edges(host, ph, tray, &new.targets);
                            if !changed {
                                recheck = Instant::now() + Duration::from_secs(3);
                            }
                        }
                        layout = Some(new);
                    }
                    scan = Instant::now() + Duration::from_secs(3);
                }
                if let Some(l) = layout.as_ref() {
                    if !clear_source(l) {
                        ready = Instant::now() + Duration::from_millis(250);
                        if SCENE.lock().unwrap().is_none() {
                            std::thread::park_timeout(Duration::from_millis(350));
                            continue;
                        }
                    } else if ready <= Instant::now()
                        && l.targets.iter().any(|(h, r, _)| !is_fullscreen(*h, *r))
                    {
                        if let Some((pix, dark)) = capture(l) {
                            let mut current = SCENE.lock().unwrap();
                            if current
                                .as_ref()
                                .is_none_or(|f| f.layout != *l || f.pix != pix || f.dark != dark)
                            {
                                *current = Some(Arc::new(Frame {
                                    layout: l.clone(),
                                    pix,
                                    dark,
                                }));
                                PostMessageW(host, 0x8001, 0, 0);
                            }
                        }
                    }
                }
            }
            std::thread::park_timeout(
                Duration::from_millis(700).min(
                    recheck
                        .saturating_duration_since(Instant::now())
                        .max(Duration::from_millis(160)),
                ),
            );
        }
    }
}

unsafe fn read_targets(a: &Automation) -> Option<Vec<(H, Rect, i32)>> {
    let mut bars = Vec::<H>::new();
    EnumWindows(enum_secondary, &mut bars as *mut _ as H);
    let mut targets = vec![];
    for h in bars {
        let br = wrect(h)?;
        let (clock, existing) = read_bar(a, h, br)?;
        // Fail closed on an unfamiliar secondary layout rather than cover native controls.
        if existing.is_empty() {
            targets.push((h, br, clock.left));
        }
    }
    Some(targets)
}
