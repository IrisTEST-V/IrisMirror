// Optional test build only. Record mouse messages actually received by the mirror.
// No injection or forwarding. Keep counts only, never save pixels.
fn trace(line: std::fmt::Arguments) {
    use std::io::Write;
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    let t = START.get_or_init(Instant::now).elapsed();
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open("pointer.log")
    {
        let _ = writeln!(f, "{:.3} {line}", t.as_secs_f64() * 1000.);
    }
}
unsafe fn pointer_event(h: H, msg: U, x: i32, y: i32) {
    trace(format_args!("msg {msg:x} {x} {y}"));
    if msg != WM_LBUTTONDOWN {
        return;
    }
    let Some((ph, _, _)) = primary() else { return };
    let Some(r) = wrect(h) else { return };
    std::thread::spawn(move || {
        let t = Instant::now();
        let mut n = 0;
        let mut hidden = 0;
        let mut empty = 0;
        let mut low = usize::MAX;
        let w = (r.h() * 2 / 3).min(r.w());
        let d = Dib::new(w, r.h()).unwrap();
        let mut old = String::new();
        while t.elapsed().as_millis() < 3000 {
            let r = wrect(h).unwrap_or(r);
            let dc = GetDC(0);
            let ok = BitBlt(d.dc, 0, 0, w, r.h(), dc, r.left, r.top, 0x40cc0020);
            ReleaseDC(0, dc);
            GdiFlush();
            if ok != 0 {
                let lit = std::slice::from_raw_parts(d.bits, d.len)
                    .chunks_exact(4)
                    .enumerate()
                    .filter(|(i, p)| {
                        *i / w as usize > 12
                            && *i / (w as usize) < (r.h() - 12) as usize
                            && p[1] > 160
                    })
                    .count();
                low = low.min(lit);
                empty += (lit < 8) as usize;
                n += 1;
            }
            hidden += (!visible_shell(h)) as usize;
            let mut s = String::new();
            for a in PANELS {
                if let Some(v) = panel(ph, a) {
                    s += &format!("{a:?} {:?}", wrect(v));
                }
            }
            for v in source_popups(ph) {
                s += &format!("tip {v} {:?}", wrect(v));
            }
            if s != old {
                trace(format_args!("seen {s}"));
                old = s;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        trace(format_args!(
            "n={n} hidden={hidden} empty={empty} min={low}"
        ));
    });
}
#[cfg(not(test))]
#[link(name = "user32")]
extern "system" {
    fn GetAsyncKeyState(key: i32) -> i16;
}
unsafe fn clock_probe(h: H, bar: H) {
    std::thread::spawn(move || {
        let mut down = false;
        while IsWindow(h) != 0 {
            let mut p = Point::default();
            let clock = GetCursorPos(&mut p) != 0
                && wrect(bar).is_some_and(|b| b.contains(p.x, p.y))
                && wrect(h).is_some_and(|r| p.x >= r.right);
            let now = clock && GetAsyncKeyState(1) < 0;
            if now != down {
                trace(format_args!("clock down={now}"));
                if now {
                    pointer_event(h, WM_LBUTTONDOWN, -1, -1);
                }
                down = now;
            }
            std::thread::sleep(Duration::from_millis(if clock { 1 } else { 8 }));
        }
    });
}
