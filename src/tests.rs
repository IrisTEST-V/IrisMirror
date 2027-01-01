#[test]
#[ignore]
fn current_overlay() {
    unsafe {
        SetProcessDpiAwarenessContext(-4);
        let h = FindWindowW(wide("IrisTrayMirrorOverlayV1").as_ptr(), std::ptr::null());
        let r = wrect(h).unwrap();
        let p = Point {
            x: r.left + 16,
            y: r.top + r.h() / 2,
        };
        let top = GetAncestor(WindowFromPoint(p), 2);
        println!(
            "rect {r:?} visible {} top={} self={} foreground={} owner={}",
            visible_shell(h),
            cls(top),
            h == top,
            cls(GetForegroundWindow()),
            cls(GetWindow(h, 4))
        );
        assert!(visible_shell(h));
        assert_eq!(h, top);
    }
}
#[test]
#[ignore]
fn live() {
    unsafe {
        SetProcessDpiAwarenessContext(-4);
        let (_co, a) = open_automation().unwrap();
        let (ph, b, t) = primary().unwrap();
        let l = survey(&a, ph, b, t).unwrap();
        println!("targets {:?} {:?}", l.targets, l.src);
        for button in &l.buttons {
            println!(
                "{} {} {:?} {:?} enabled {} label length {}",
                button.class,
                button.id,
                button.action,
                button.rect,
                button.enabled,
                button.label.len()
            );
        }
        let mut pt = Point::default();
        let has_pointer = GetCursorPos(&mut pt) != 0;
        println!("clear {} pointer accessible={has_pointer} in tray={} full={} foreground={} source hit={}", clear_source(&l),t.contains(pt.x,pt.y),is_fullscreen(ph,b),GetForegroundWindow()!=0,cls(GetAncestor(WindowFromPoint(Point{x:l.src.left+10,y:b.top+20}),2)));
        assert!(capture(&l).is_some());
    }
}
#[test]
fn secondary_fullscreen_only() {
    let m = Rect {
        left: -2560,
        right: 0,
        top: 0,
        bottom: 1440,
    };
    assert!(covers_monitor(m, m));
    assert!(!covers_monitor(Rect { bottom: 1380, ..m }, m));
    assert!(!covers_monitor(
        Rect {
            left: 0,
            right: 2560,
            ..m
        },
        m
    ));
}
#[test]
fn light_dark_and_reject_hover() {
    let src = Rect {
        left: 0,
        top: 0,
        right: 40,
        bottom: 60,
    };
    let button = Button {
        rect: src,
        hit: src,
        label: String::new(),
        id: String::new(),
        class: String::new(),
        action: Action::Shell,
        enabled: true,
    };
    let l = Layout {
        ph: 1,
        bar: src,
        tray: src,
        src,
        buttons: vec![button],
        targets: vec![],
    };
    for bg in [25u8, 225] {
        let mut raw = vec![bg; 40 * 60 * 4];
        for y in 24..36 {
            raw[(40 * y + 17) * 4..(40 * y + 23) * 4].fill(255 - bg);
        }
        let (_, dark) = decode(&raw, &l).unwrap();
        assert_eq!(dark, bg < 128);
        for x in 0..40 {
            raw[(40 * 12 + x) * 4..(40 * 12 + x + 1) * 4].fill(bg + 12);
        }
        assert!(decode(&raw, &l).is_none());
        for y in 5..55 {
            for x in 0..40 {
                if !(24..36).contains(&y) || !(17..23).contains(&x) {
                    raw[(40 * y + x) * 4..(40 * y + x + 1) * 4].fill(bg + 12);
                }
            }
        }
        let (glyphs, _) = decode(&raw, &l).unwrap();
        assert_eq!(glyphs[(40 * 30 + 6) * 4 + 3], 1);
        assert!(glyphs[(40 * 30 + 20) * 4 + 3] > 100);
    }
}
#[test]
fn disabled_and_gap() {
    let s = Rect {
        left: 0,
        top: 0,
        right: 75,
        bottom: 60,
    };
    let mut b = Button {
        rect: s,
        hit: Rect {
            left: 5,
            right: 35,
            ..s
        },
        label: String::new(),
        id: String::new(),
        class: String::new(),
        action: Action::Quick,
        enabled: true,
    };
    let mut l = Layout {
        ph: 1,
        bar: s,
        tray: s,
        src: s,
        buttons: vec![b.clone()],
        targets: vec![],
    };
    b.hit = Rect {
        left: 40,
        right: 70,
        ..s
    };
    l.buttons.push(b);
    let mut o = Overlay {
        window: 0,
        bar: 0,
        frame: Arc::new(Frame {
            layout: l,
            pix: vec![],
            dark: true,
        }),
        dst: Rect {
            left: -201,
            right: -126,
            ..s
        },
        shown: true,
        hover: Hover::new(),
    };
    for x in 0..75 {
        assert_eq!(hit(&o, x, 30).unwrap().rect, o.dst);
    }
    for b in &mut Arc::get_mut(&mut o.frame).unwrap().layout.buttons {
        b.enabled = false
    }
    assert!(hit(&o, 18, 30).is_none());
}
#[link(name = "user32")]
extern "system" {
    fn GetGuiResources(process: H, flag: U) -> U;
}
#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentProcess() -> H;
}
unsafe fn resources() -> (U, U) {
    (
        GetGuiResources(GetCurrentProcess(), 0),
        GetGuiResources(GetCurrentProcess(), 1),
    )
}
unsafe fn sample(r: Rect, owner: H, label: &str) {
    let center = Point {
        x: r.left + r.w() / 2,
        y: r.top + r.h() / 2,
    };
    let top = GetAncestor(WindowFromPoint(center), 2);
    assert_eq!(top, owner, "covered by {}", cls(top));
    let d = Dib::new(r.w(), r.h()).unwrap();
    let dc = GetDC(0);
    let ok = BitBlt(d.dc, 0, 0, r.w(), r.h(), dc, r.left, r.top, 0x40cc0020);
    ReleaseDC(0, dc);
    GdiFlush();
    assert_ne!(ok, 0);
    std::fs::write(
        format!("{label}.bgra"),
        std::slice::from_raw_parts(d.bits, d.len),
    )
    .unwrap();
}
#[test]
#[ignore]
fn lab() {
    unsafe {
        SetProcessDpiAwarenessContext(-4);
        let (_co, a) = open_automation().unwrap();
        let (ph, b, t) = primary().unwrap();
        let l = survey(&a, ph, b, t).unwrap();
        let (pix, dark) = capture(&l).unwrap();
        let (bar, br, right) = l.targets[0];
        let dst = aligned_crop(l.src, Rect { right, ..br }).unwrap();
        let f = Arc::new(Frame {
            layout: l.clone(),
            pix,
            dark,
        });
        *SCENE.lock().unwrap() = Some(f.clone());
        drop(a);
        drop(_co);
        let _deadline = TestDeadline::new();
        let instance = GetModuleHandleW(std::ptr::null());
        let name = wide("IrisTrayMirrorLab");
        let tip = wide("IrisTrayMirrorTooltipV1");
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
        assert_ne!(RegisterClassExW(&wc), 0);
        wc.class = tip.as_ptr();
        assert_ne!(RegisterClassExW(&wc), 0);
        update(instance, name.as_ptr());
        let h = OVERLAYS.with(|cell| cell.borrow()[0].window);
        println!("owner {} expected {} dst {dst:?}", GetWindow(h, 4), bar);
        assert_eq!(GetWindow(h, 4), bar);
        let pause = |ms| std::thread::sleep(Duration::from_millis(ms));
        pause(160);
        sample(l.src, ph, "primary");
        sample(dst, h, "normal");
        for (i, b) in l.buttons.iter().enumerate() {
            let mapped = map_rect(l.src, dst, b.hit).unwrap();
            let x = (mapped.left + mapped.right) / 2 - dst.left;
            let point = ((dst.h() as H / 2) << 16) + x as H;
            wndproc(h, WM_MOUSEMOVE, 0, point);
            pause(160);
            wndproc(h, WM_TIMER, 2, 0);
            pause(70);
            sample(dst, h, &format!("hover{i}"));
            if i < 5 {
                pause(420);
                wndproc(h, WM_TIMER, 2, 0);
                with_overlay(h, |o| println!("tip {:?}", wrect(o.hover.tip)));
            }
            wndproc(h, WM_LBUTTONDOWN, 1, point);
            pause(90);
            sample(dst, h, &format!("pressed{i}"));
            pause(700);
            sample(dst, h, &format!("held{i}"));
            // Release outside. Never invoke a Shell action or change a setting from a test.
            wndproc(h, WM_LBUTTONUP, 0, 0xffff);
            with_overlay(h, |o| assert!(o.hover.down.is_none() && !o.hover.popup));
        }
        let begin = resources();
        for i in 0..400 {
            let b = &l.buttons[i % l.buttons.len()];
            let point = ((dst.h() as H / 2) << 16)
                + (map_rect(l.src, dst, b.hit).unwrap().left - dst.left + 3) as H;
            wndproc(h, WM_MOUSEMOVE, 0, point);
            wndproc(h, WM_LBUTTONDOWN, 1, point);
            wndproc(h, WM_LBUTTONUP, 0, 0xffff);
        }
        println!("400 cancel cycles GDI/USER {begin:?} -> {:?}", resources());
        assert_eq!(begin, resources());
        OVERLAYS.with(|cell| {
            for o in cell.borrow_mut().iter_mut() {
                drop_overlay(o)
            }
        });
    }
}
#[link(name = "user32")]
extern "system" {
    fn GetAsyncKeyState(key: i32) -> i16;
}
#[test]
#[ignore]
fn observe() {
    unsafe {
        SetProcessDpiAwarenessContext(-4);
        let h = FindWindowW(wide("IrisTrayMirrorOverlayV1").as_ptr(), std::ptr::null());
        assert!(h != 0);
        let r = wrect(h).unwrap();
        let bar = GetWindow(h, 4);
        let mut pid = 0;
        GetWindowThreadProcessId(h, &mut pid);
        let proc = OpenProcess(0x400, 0, pid);
        assert_ne!(proc, 0);
        let res = || (GetGuiResources(proc, 0), GetGuiResources(proc, 1));
        let start = Instant::now();
        let mut n = 0;
        let mut cover = 0;
        let mut bybar = 0;
        let mut old = String::new();
        println!(
            "overlay {h} {r:?} {} owner {} pid {pid}, GDI/USER {:?}",
            IsWindowVisible(h),
            cls(bar),
            res()
        );
        let mut last = 0;
        while start.elapsed().as_secs() < 70 {
            let mut pos = Point::default();
            GetCursorPos(&mut pos);
            let inbar = wrect(bar).is_some_and(|b| b.contains(pos.x, pos.y) && pos.x >= r.left);
            let top = GetAncestor(
                WindowFromPoint(Point {
                    x: r.left + r.w() / 2,
                    y: r.top + r.h() / 2,
                }),
                2,
            );
            let fg = GetForegroundWindow();
            let c = cls(fg);
            if fg != last
                && matches!(
                    c.as_str(),
                    "Shell_TrayWnd"
                        | "Shell_SecondaryTrayWnd"
                        | "ControlCenterWindow"
                        | "Shell_InputSwitchDismissOverlay"
                        | "TopLevelWindowForOverflowXamlIsland"
                        | "Windows.UI.Core.CoreWindow"
                        | "Xaml_WindowedPopupClass"
                )
            {
                println!("{} {c} {:?}", start.elapsed().as_millis(), wrect(fg));
            }
            last = fg;
            n += 1;
            if top != h {
                cover += 1;
            }
            if top == bar {
                bybar += 1;
            }
            let line = format!(
                "top={} inside={} down={}",
                cls(top),
                inbar,
                inbar && GetAsyncKeyState(1) < 0
            );
            if old != line {
                println!("{} {line}", start.elapsed().as_millis());
                old = line;
            }
            std::thread::sleep(Duration::from_millis(if inbar { 4 } else { 25 }));
        }
        println!(
            "samples {n} covered {cover}, by taskbar {bybar} GDI/USER {:?}",
            res()
        );
        CloseHandle(proc);
    }
}

#[test]
fn routes_only_real_shell_classes() {
    assert_eq!(
        native_class(Action::Language),
        Some("Shell_InputSwitchTopLevelWindow")
    );
    assert_eq!(native_class(Action::Quick), Some("ControlCenterWindow"));
    assert_eq!(native_class(Action::Shell), None);
    assert!(overflow_name("Показать скрытые значки Скрыть"));
    assert!(!overflow_name("Windows Update"));
}
#[test]
fn full_height_quick_settings() {
    let a = Rect {
        left: 0,
        top: 0,
        right: 2560,
        bottom: 1380,
    };
    let b = Rect {
        left: -2560,
        right: 0,
        ..a
    };
    let p = Rect { left: 2080, ..a };
    assert_eq!(
        aligned_panel(a, b, p),
        Some(Rect {
            left: -480,
            right: 0,
            ..a
        })
    );
    assert_eq!(aligned_panel(a, Rect { bottom: 1000, ..b }, p), None);
    assert_eq!(aligned_panel(a, b, Rect { left: -2560, ..a }), None);
}
#[link(name = "user32")]
extern "system" {
    fn PeekMessageW(m: *mut Msg, h: H, a: U, b: U, f: U) -> B;
}
unsafe fn pump(ms: u64) {
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(ms) {
        let mut m: Msg = std::mem::zeroed();
        while PeekMessageW(&mut m, 0, 0, 0, 1) != 0 {
            DispatchMessageW(&m);
        }
        std::thread::sleep(Duration::from_millis(4));
    }
}
// Run alone with no other mirror instance and no open system flyout.
#[test]
#[ignore]
fn native_panels() {
    unsafe {
        SetProcessDpiAwarenessContext(-4);
        let (_co, a) = open_automation().unwrap();
        let (ph, b, t) = primary().unwrap();
        let l = survey(&a, ph, b, t).unwrap();
        let (pix, dark) = capture(&l).unwrap();
        let (bar, br, right) = l.targets[0];
        let dst = aligned_crop(l.src, Rect { right, ..br }).unwrap();
        let f = Arc::new(Frame {
            layout: l.clone(),
            pix,
            dark,
        });
        *SCENE.lock().unwrap() = Some(f.clone());
        drop(a);
        drop(_co);
        let _deadline = TestDeadline::new();
        let instance = GetModuleHandleW(std::ptr::null());
        let name = wide("IrisTrayMirrorLab");
        let tip = wide("IrisTrayMirrorTooltipV1");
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
        assert_ne!(RegisterClassExW(&wc), 0);
        wc.class = tip.as_ptr();
        assert_ne!(RegisterClassExW(&wc), 0);
        update(instance, name.as_ptr());
        let h = OVERLAYS.with(|cell| cell.borrow()[0].window);
        println!("owner {} expected {} dst {dst:?}", GetWindow(h, 4), bar);
        assert_eq!(GetWindow(h, 4), bar);

        let mut count = 0;
        for button in l.buttons.iter().filter(|b| {
            matches!(
                b.action,
                Action::Quick | Action::Language | Action::Overflow
            )
        }) {
            let action = button.action;
            assert!(panel(ph, action).is_none());
            let r = map_rect(l.src, dst, button.hit).unwrap();
            let point =
                (((r.top + r.h() / 2 - dst.top) as H) << 16) + (r.left + r.w() / 2 - dst.left) as H;
            println!("input {action:?} {} {r:?}", button.class);
            wndproc(h, WM_LBUTTONDOWN, 1, point);
            wndproc(h, WM_LBUTTONUP, 0, point);
            for ms in [250, 800] {
                pump(ms);
                let win = panel(ph, action).expect("no verified Shell window");
                let r = wrect(win).unwrap();
                let point = Point {
                    x: r.left + r.w() / 2,
                    y: r.bottom - (r.h() / 2).min(80),
                };
                let hit = GetAncestor(WindowFromPoint(point), 2);
                let content = pumped(|| {
                    let (_com, client) = open_automation().unwrap();
                    client
                        .elements(win)
                        .iter()
                        .filter_map(|e| element_bounds(e))
                        .filter(|q| q.inside(r) && q.h() < r.h() * 3 / 4)
                        .count()
                });
                println!("{} {win} {r:?} hit={hit} UIA nodes={content}", cls(win));
                assert_eq!(hit, win);
                assert!(r.inside(work_area(bar).unwrap()));
                assert!(content > 0);
            }
            assert!(pumped(|| invoke(ph, button)));
            pump(550);
            assert!(panel(ph, action).is_none());
            assert!(pumped(|| invoke(ph, button)));
            pump(500);
            let win = panel(ph, action).expect("primary did not reopen");
            let r = wrect(win).unwrap();
            println!("primary {win} {r:?}");
            assert!(r.inside(work_area(ph).unwrap()));
            assert!(pumped(|| invoke(ph, button)));
            pump(500);
            assert!(panel(ph, action).is_none());
            count += 1;
        }
        assert!(count > 0);
        OVERLAYS.with(|cell| {
            for o in cell.borrow_mut().iter_mut() {
                drop_overlay(o)
            }
        });
    }
}

// Exercise the actual mirror handler without global mouse or keyboard injection.
#[test]
#[ignore]
fn transitions() {
    unsafe {
        SetProcessDpiAwarenessContext(-4);
        let (_co, a) = open_automation().unwrap();
        let (ph, b, t) = primary().unwrap();
        let l = survey(&a, ph, b, t).unwrap();
        let (pix, dark) = capture(&l).unwrap();
        let (bar, br, right) = l.targets[0];
        let dst = aligned_crop(l.src, Rect { right, ..br }).unwrap();
        let f = Arc::new(Frame {
            layout: l.clone(),
            pix,
            dark,
        });
        *SCENE.lock().unwrap() = Some(f.clone());
        drop(a);
        drop(_co);
        let _deadline = TestDeadline::new();
        let instance = GetModuleHandleW(std::ptr::null());
        let name = wide("IrisTrayMirrorLab");
        let tip = wide("IrisTrayMirrorTooltipV1");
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
        assert_ne!(RegisterClassExW(&wc), 0);
        wc.class = tip.as_ptr();
        assert_ne!(RegisterClassExW(&wc), 0);
        update(instance, name.as_ptr());
        let h = OVERLAYS.with(|cell| cell.borrow()[0].window);
        println!("owner {} expected {} dst {dst:?}", GetWindow(h, 4), bar);
        assert_eq!(GetWindow(h, 4), bar);

        let rect = |act| {
            map_rect(
                l.src,
                dst,
                l.buttons.iter().find(|b| b.action == act).unwrap().hit,
            )
            .unwrap()
        };
        let press = |act| {
            let r = rect(act);
            let pt =
                (((r.top + r.h() / 2 - dst.top) as H) << 16) + (r.left + r.w() / 2 - dst.left) as H;
            wndproc(h, WM_LBUTTONDOWN, 1, pt);
            wndproc(h, WM_LBUTTONUP, 0, pt);
        };
        let check = |act| {
            let win = panel(ph, act).expect("missing panel");
            let wr = wrect(win).unwrap();
            let pt = Point {
                x: wr.right - wr.w() / 2,
                y: wr.bottom - 70,
            };
            println!(
                "current {act:?} {wr:?} hit {} expected {win}",
                GetAncestor(WindowFromPoint(pt), 2)
            );
            assert!(wr.inside(work_area(bar).unwrap()));
            assert_eq!(GetAncestor(WindowFromPoint(pt), 2), win);
            assert!(pumped(|| notification_center()).is_none());
            for other in PANELS {
                if act != other {
                    assert!(panel(ph, other).is_none());
                }
            }
        };
        let arrow = rect(Action::Overflow);
        let sample_arrow = || {
            let dib = Dib::new(arrow.w(), arrow.h()).unwrap();
            let dc = GetDC(0);
            BitBlt(
                dib.dc,
                0,
                0,
                arrow.w(),
                arrow.h(),
                dc,
                arrow.left,
                arrow.top,
                0x40cc0020,
            );
            ReleaseDC(0, dc);
            GdiFlush();
            let p = std::slice::from_raw_parts(dib.bits, dib.len);
            let bright = p.chunks_exact(4).filter(|v| v[1] > 140).count();
            let moment = p
                .chunks_exact(4)
                .enumerate()
                .filter(|(_, v)| v[1] > 140)
                .map(|(i, _)| (i % arrow.w() as usize) as i64 * (i / arrow.w() as usize) as i64)
                .sum::<i64>();
            (bright, moment)
        };
        pump(150);
        assert!(pumped(|| notification_center()).is_none());
        assert!(PANELS.iter().all(|&a| panel(ph, a).is_none()));
        for target in [Action::Quick, Action::Language, Action::Overflow] {
            assert!(pumped(|| toggle_clock(bar, None)));
            pump(550);
            assert!(
                pumped(|| notification_center()).is_some(),
                "calendar did not open"
            );
            println!("clock to {target:?}");
            press(target);
            if target == Action::Overflow {
                let mut frames = vec![];
                for _ in 0..15 {
                    pump(14);
                    frames.push(sample_arrow());
                }
                println!("arrow frames {frames:?}");
                assert!(frames.iter().all(|p| p.0 > 5));
                frames.dedup();
                let mut enabled = 1;
                SystemParametersInfoW(0x1042, 0, &mut enabled, 0);
                if enabled != 0 {
                    assert!(frames.len() > 2);
                }
            }
            pump(750);
            check(target);
            press(target);
            pump(800);
            assert!(panel(ph, target).is_none());
        }
        for target in [
            Action::Overflow,
            Action::Quick,
            Action::Language,
            Action::Overflow,
        ] {
            press(target);
            pump(780);
            check(target);
            let side = rect(if target == Action::Quick {
                Action::Language
            } else {
                Action::Quick
            });
            let p = Point {
                x: side.left + side.w() / 2,
                y: side.top + 8,
            };
            let top = GetAncestor(WindowFromPoint(p), 2);
            let measure = || {
                let d = Dib::new(1, 1).unwrap();
                let dc = GetDC(0);
                BitBlt(d.dc, 0, 0, 1, 1, dc, p.x, p.y, 0x40cc0020);
                ReleaseDC(0, dc);
                GdiFlush();
                *d.bits.add(1) as i32
            };
            let initial = measure();
            with_overlay(h, |o| {
                pointer_feedback(o, p);
                assert!(o.hover.current.is_some());
                std::thread::sleep(Duration::from_millis(140));
                tick(o);
            });
            std::thread::sleep(Duration::from_millis(42));
            let lit = measure();
            println!("neighbor top={} change {initial} to {lit}", cls(top));
            assert!((lit - initial).abs() > 4);
        }
        press(Action::Overflow);
        pump(660);
        press(Action::Quick);
        pump(25);
        press(Action::Overflow);
        pump(26);
        press(Action::Language);
        pump(1300);
        check(Action::Language);
        press(Action::Language);
        pump(650);
        assert!(PANELS.iter().all(|&a| panel(ph, a).is_none()));
        OVERLAYS.with(|cell| {
            for o in cell.borrow_mut().iter_mut() {
                drop_overlay(o)
            }
        });
    }
}
#[test]
fn reject_empty_chevron() {
    let r = Rect {
        left: 10,
        top: 0,
        right: 50,
        bottom: 60,
    };
    let b = Button {
        rect: r,
        hit: r,
        label: String::new(),
        id: String::new(),
        class: String::new(),
        action: Action::Overflow,
        enabled: true,
    };
    let l = Layout {
        ph: 1,
        bar: r,
        tray: r,
        src: r,
        buttons: vec![b],
        targets: vec![],
    };
    let mut raw = vec![30u8; 40 * 60 * 4];
    for x in 16..24 {
        raw[(40 * 30 + x) * 4..(40 * 30 + x + 1) * 4].fill(230);
    }
    assert!(decode(&raw, &l).is_none());
}
#[test]
fn open_chevron_is_inverted() {
    let r = Rect {
        left: 4,
        top: 0,
        right: 44,
        bottom: 60,
    };
    let l = Layout {
        ph: 1,
        bar: r,
        tray: r,
        src: r,
        buttons: vec![],
        targets: vec![],
    };
    let mut f = Frame {
        layout: l,
        pix: vec![0; 40 * 60 * 4],
        dark: true,
    };
    let off = (40 * 27 + 18) * 4;
    f.pix[off..off + 4].copy_from_slice(&[80, 70, 30, 90]);
    assert_eq!(turned(&f, r, 25.5, 32.5, 0.0, -1.0), [80, 70, 30, 90]);
    assert_eq!(turned(&f, r, 22.5, 27.5, 0.0, 1.0), [80, 70, 30, 90]);
}

unsafe fn tips(ph: H) -> Vec<H> {
    let mut h = 0;
    let mut list = vec![];
    for _ in 0..48 {
        h = FindWindowExW(
            0,
            h,
            wide("Xaml_WindowedPopupClass").as_ptr(),
            std::ptr::null(),
        );
        if h == 0 {
            break;
        }
        if process_of(h) == process_of(ph) && visible_shell(h) {
            list.push(h)
        }
    }
    list
}
#[test]
#[ignore]
fn tip_probe() {
    unsafe {
        SetProcessDpiAwarenessContext(-4);
        let (_co, a) = open_automation().unwrap();
        let (ph, b, t) = primary().unwrap();
        let l = survey(&a, ph, b, t).unwrap();
        let (bar, _, _) = l.targets[0];
        let mut seen = vec![];
        let mut persistent = 0;
        for bt in l.buttons.iter().filter(|v| v.action != Action::Shell) {
            for i in 0..2 {
                let start = Instant::now();
                println!("action {:?} {} {}", bt.action, bt.class, i);
                let win = route(ph, bt, bar);

                for _ in 0..75 {
                    for h in tips(ph) {
                        if seen.contains(&h) {
                            continue;
                        }
                        seen.push(h);
                        println!(
                            "thread match {} valid owner {}",
                            GetWindowThreadProcessId(ph, null_mut())
                                == GetWindowThreadProcessId(h, null_mut()),
                            tray_host(ph, h)
                        );
                        println!(
                            "Xaml at {}ms {h} {:?} fg {} owner {}",
                            start.elapsed().as_millis(),
                            wrect(h),
                            cls(GetForegroundWindow()),
                            GetWindow(h, 4)
                        );
                        for e in a.elements(h).iter().take(6) {
                            let name = get_text(e, 23);
                            println!(
                                "{} name matches {} length {} {:?}",
                                get_text(e, 30),
                                name == bt.label,
                                name.len(),
                                element_bounds(e)
                            );
                        }
                    }

                    std::thread::sleep(Duration::from_millis(20));
                }
                persistent += tips(ph).len();
                println!("panel {win:?}  visible popup {:?}", tips(ph));
            }
        }
        assert_eq!(persistent, 0);
    }
}
#[test]
fn both_clock_shapes() {
    let bar = Rect {
        left: -2560,
        top: 1380,
        right: 0,
        bottom: 1440,
    };
    for (class, edge) in [
        ("SystemTray.OmniButtonLeft", -45),
        ("SystemTray.OmniButton", -10),
    ] {
        let r = Rect {
            left: edge - 81,
            right: edge,
            ..bar
        };
        assert!(is_clock(class, r, bar));
        assert!(!is_clock("SystemTray.OmniButtonRight", r, bar));
        assert!(!is_clock(
            class,
            Rect {
                left: -640,
                right: -560,
                ..r
            },
            bar
        ));
    }
}
#[test]
fn tooltip_must_match_anchor() {
    let anchor = Rect {
        left: 2324,
        top: 1380,
        right: 2379,
        bottom: 1440,
    };
    let tooltip = Rect {
        left: 2125,
        top: 1246,
        right: 2522,
        bottom: 1365,
    };
    assert!(near_source_tip(tooltip, anchor));
    assert!(!near_source_tip(
        Rect {
            left: -435,
            right: -5,
            ..tooltip
        },
        anchor
    ));
    assert!(!near_source_tip(
        Rect {
            bottom: 1280,
            ..tooltip
        },
        anchor
    ));
    assert!(!near_source_tip(Rect { top: 0, ..tooltip }, anchor));
}
#[test]
#[ignore]
fn continuity() {
    unsafe {
        SetProcessDpiAwarenessContext(-4);
        let (_co, a) = open_automation().unwrap();
        let (ph, b, t) = primary().unwrap();
        let l = survey(&a, ph, b, t).unwrap();
        let (pix, dark) = capture(&l).unwrap();
        let (bar, br, right) = l.targets[0];
        let dst = aligned_crop(l.src, Rect { right, ..br }).unwrap();
        let f = Arc::new(Frame {
            layout: l.clone(),
            pix,
            dark,
        });
        *SCENE.lock().unwrap() = Some(f.clone());
        drop(a);
        drop(_co);
        let _deadline = TestDeadline::new();
        let instance = GetModuleHandleW(std::ptr::null());
        let name = wide("IrisTrayMirrorLab");
        let tip = wide("IrisTrayMirrorTooltipV1");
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
        assert_ne!(RegisterClassExW(&wc), 0);
        wc.class = tip.as_ptr();
        assert_ne!(RegisterClassExW(&wc), 0);
        update(instance, name.as_ptr());
        let h = OVERLAYS.with(|cell| cell.borrow()[0].window);
        println!("owner {} expected {} dst {dst:?}", GetWindow(h, 4), bar);
        assert_eq!(GetWindow(h, 4), bar);

        let rect = |act| {
            map_rect(
                l.src,
                dst,
                l.buttons.iter().find(|b| b.action == act).unwrap().hit,
            )
            .unwrap()
        };
        let press = |act| {
            let r = rect(act);
            let pt =
                (((r.top + r.h() / 2 - dst.top) as H) << 16) + (r.left + r.w() / 2 - dst.left) as H;
            wndproc(h, WM_LBUTTONDOWN, 1, pt);
            wndproc(h, WM_LBUTTONUP, 0, pt);
        };

        pump(200);
        // Model a changed TrayNotifyWnd width while preserving the previous
        // clean pixels. This is a local scene, not a modification of Explorer.
        let mut stale = l.clone();
        stale.tray.left += stale.bar.h() / 2;
        *SCENE.lock().unwrap() = Some(Arc::new(Frame {
            layout: stale,
            pix: f.pix.clone(),
            dark,
        }));
        update(instance, name.as_ptr());
        assert!(visible_shell(h));
        *SCENE.lock().unwrap() = Some(f.clone());
        ShowWindow(h, SW_HIDE);
        assert_eq!(IsWindowVisible(h), 0);
        update(instance, name.as_ptr());
        pump(100);
        assert!(visible_shell(h));
        println!("changed source width and forced hide recovered");
        let mark = rect(Action::Overflow);
        let arrow_top = || {
            GetAncestor(
                WindowFromPoint(Point {
                    x: mark.left + mark.w() / 2,
                    y: mark.top + mark.h() / 2,
                }),
                2,
            )
        };
        // Request a lower position for our test window only.
        SetWindowPos(h, bar, 0, 0, 0, 0, 0x213);
        println!("after test reorder {}", cls(arrow_top()));
        pump(200);
        update(instance, name.as_ptr());
        println!("after recovery {}", cls(arrow_top()));
        assert_eq!(arrow_top(), h);
        let dib = Dib::new(mark.w(), mark.h()).unwrap();
        let mut samples = 0;
        let mut blank = 0;
        let mut hidden = 0;
        let mut covered = 0;
        let mut tooltip_samples = 0;
        let mut max_tip = 0;
        let mut streak = 0;
        println!(
            "preexisting XAML {:?}",
            source_popups(ph)
                .into_iter()
                .map(|h| (h, wrect(h)))
                .collect::<Vec<_>>()
        );
        let mut simulated_update = Instant::now();
        let begin = resources();
        let host = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            wide("STATIC").as_ptr(),
            std::ptr::null(),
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
        assert_ne!(host, 0);
        std::thread::spawn(move || worker(host));
        let mut watch = |ms: u64| {
            let start = Instant::now();
            while start.elapsed() < Duration::from_millis(ms) {
                pump(6);
                if simulated_update.elapsed() >= Duration::from_millis(100) {
                    update(instance, name.as_ptr());
                    simulated_update = Instant::now();
                }
                samples += 1;
                if !visible_shell(h) {
                    hidden += 1;
                    continue;
                }
                if !source_popups(ph).is_empty() {
                    if streak == 0 {
                        println!(
                            "XAML at sample {samples} {:?}",
                            source_popups(ph)
                                .into_iter()
                                .map(|h| (h, wrect(h)))
                                .collect::<Vec<_>>()
                        );
                    }
                    streak += 1;
                    max_tip = max_tip.max(streak);
                    tooltip_samples += 1;
                } else {
                    streak = 0;
                }
                let pt = Point {
                    x: mark.left + mark.w() / 2,
                    y: mark.top + mark.h() / 2,
                };
                let top = GetAncestor(WindowFromPoint(pt), 2);
                if top != h && cls(top) != "Shell_InputSwitchDismissOverlay" {
                    covered += 1;
                    continue;
                }
                let dc = GetDC(0);
                let ok = BitBlt(
                    dib.dc,
                    0,
                    0,
                    mark.w(),
                    mark.h(),
                    dc,
                    mark.left,
                    mark.top,
                    0x40cc0020,
                );
                ReleaseDC(0, dc);
                GdiFlush();
                assert_ne!(ok, 0);
                let pixels = std::slice::from_raw_parts(dib.bits, dib.len);
                let contrast = pixels
                    .chunks_exact(4)
                    .filter(|p| p[1].abs_diff(pixels[(mark.w() * 8 * 4 + 1) as usize]) > 65)
                    .count();
                if contrast < 6 {
                    blank += 1;
                }
            }
        };
        // A press of known duration, independent of any desktop input tool.
        for button in &l.buttons {
            let r = map_rect(l.src, dst, button.hit).unwrap();
            let pt =
                (((r.top + r.h() / 2 - dst.top) as H) << 16) + (r.left + r.w() / 2 - dst.left) as H;
            wndproc(h, WM_LBUTTONDOWN, 1, pt);
            watch(2000);
            assert!(with_overlay(h, |o| o.hover.down.is_some()).unwrap());
            wndproc(h, 0x1f, 0, 0);
            assert!(with_overlay(h, |o| o.hover.down.is_none()).unwrap());
            println!(
                "held {:?} {} 2000 ms then cancelled",
                button.action, button.class
            );
        }
        for round in 0..2 {
            for target in [Action::Overflow, Action::Quick, Action::Language] {
                press(target);
                watch(1480);
                let win = panel(ph, target).expect("no panel after 1.48s");
                assert!(wrect(win).unwrap().inside(work_area(bar).unwrap()));
                println!("round {round}: {target:?} on left");
                assert!(source_popups(ph).is_empty());
            }
            press(Action::Language);
            watch(1100);
            assert!(PANELS.iter().all(|&a| panel(ph, a).is_none()));
        }
        watch(1200);
        println!("samples {samples} hidden {hidden} empty {blank} covered {covered} xaml samples {tooltip_samples} max streak {max_tip}, GDI/USER {begin:?} -> {:?}",resources());
        assert_eq!(hidden + blank + covered, 0);
        assert!(max_tip < 12);
        DestroyWindow(host);
        OVERLAYS.with(|cell| {
            for o in cell.borrow_mut().iter_mut() {
                drop_overlay(o)
            }
        });
    }
}

// An owned Win32 window shares the taskbar input queue. Keep pumping it
// while resolving COM providers, including in interactive tests.
unsafe fn pumped<T: Send>(f: impl FnOnce() -> T + Send) -> T {
    std::thread::scope(|s| {
        let worker = s.spawn(f);
        while !worker.is_finished() {
            pump(4);
        }
        worker.join().unwrap()
    })
}
struct TestDeadline(std::sync::mpsc::Sender<()>);
impl TestDeadline {
    fn new() -> Self {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            if rx.recv_timeout(Duration::from_secs(40))
                == Err(std::sync::mpsc::RecvTimeoutError::Timeout)
            {
                eprintln!("test exceeded its desktop deadline");
                std::process::exit(124)
            }
        });
        Self(tx)
    }
}
impl Drop for TestDeadline {
    fn drop(&mut self) {
        let _ = self.0.send(());
    }
}
#[test]
#[ignore]
fn desktop_state() {
    unsafe {
        let _deadline = TestDeadline::new();
        SetProcessDpiAwarenessContext(-4);
        let (ph, _, _) = primary().unwrap();
        println!("clock={:?}", notification_center());
        println!(
            "existing source popups {:?}",
            source_popups(ph)
                .into_iter()
                .map(|h| (h, wrect(h)))
                .collect::<Vec<_>>()
        );
        for a in PANELS {
            println!("{a:?}: {:?}", panel(ph, a));
        }
    }
}

#[test]
fn focus_outline_does_not_veto_the_frame() {
    let src = Rect {
        left: -40,
        top: 0,
        right: 0,
        bottom: 60,
    };
    let button = Button {
        rect: src,
        hit: src,
        label: String::new(),
        id: String::new(),
        class: String::new(),
        action: Action::Language,
        enabled: true,
    };
    let l = Layout {
        ph: 1,
        bar: src,
        tray: src,
        src,
        buttons: vec![button],
        targets: vec![],
    };
    for (base, stroke) in [(31u8, 255u8), (236, 0)] {
        let mut raw = vec![base; 40 * 60 * 4];
        for y in 23..37 {
            raw[4 * (40 * y + 16)..4 * (40 * y + 24)].fill(stroke);
        }
        let clean = decode(&raw, &l).unwrap().0;
        for y in 0..60 {
            for x in 0..40 {
                if y == 3 || y == 56 || x == 1 || x == 38 {
                    let i = 4 * (40 * y + x);
                    raw[i..i + 4].fill(stroke);
                }
            }
        }
        let decoded = decode(&raw, &l).unwrap().0;
        assert_eq!(decoded, clean);
    }
}

// Sample two narrow bands in the expected footprint. No frames saved.
// Direct opening at the same coordinates is a positive control.
#[test]
#[ignore]
fn flash_probe() {
    unsafe {
        SetProcessDpiAwarenessContext(-4);
        let (_co, a) = open_automation().unwrap();
        let (ph, b, t) = primary().unwrap();
        let l = survey(&a, ph, b, t).unwrap();
        let (bar, _, _) = l.targets[0];
        assert!(clear_source(&l));
        for button in l.buttons.iter().filter(|v| v.action != Action::Shell) {
            let action = button.action;
            let x = (button.hit.left + button.hit.right) / 2 - 6;
            let top = b.top - 2 * b.h();
            let d = Dib::new(12, 2 * b.h()).unwrap();
            let sample = || {
                let dc = GetDC(0);
                let ok = BitBlt(d.dc, 0, 0, 12, 2 * b.h(), dc, x, top, 0x40cc0020);
                ReleaseDC(0, dc);
                GdiFlush();
                assert_ne!(ok, 0);
                std::slice::from_raw_parts(d.bits, d.len).to_vec()
            };
            assert!(PANELS.iter().all(|&a| panel(ph, a).is_none()));
            for phase in 0..3 {
                let before = sample();
                let start = Instant::now();
                let mut n = [0; 3];
                let mut changed = [0; 3];
                let mut peak = [0u8; 3];
                let mut marks = vec![];
                std::thread::scope(|s| {
                    let run = s.spawn(|| {
                        std::thread::sleep(Duration::from_millis(100));
                        if phase == 2 {
                            assert!(invoke(ph, button));
                        } else {
                            route(ph, button, bar);
                        }
                    });
                    while start.elapsed().as_millis() < 1600 {
                        let now = sample();
                        let ms = start.elapsed().as_millis();
                        let i = if ms < 95 {
                            0
                        } else if ms < 680 {
                            1
                        } else {
                            2
                        };
                        let mut pixels = 0;
                        for (a, z) in now.chunks_exact(4).zip(before.chunks_exact(4)) {
                            let diff = (0..3).map(|k| a[k].abs_diff(z[k])).max().unwrap();
                            peak[i] = peak[i].max(diff);
                            pixels += (diff > 10) as usize;
                        }
                        n[i] += 1;
                        if pixels >= 20 {
                            changed[i] += 1;
                            if marks.len() < 6 {
                                marks.push((ms, pixels));
                            }
                        }
                        std::thread::sleep(Duration::from_millis(1));
                    }
                    run.join().unwrap();
                });
                println!("{action:?} {} phase={phase} n={n:?} changed={changed:?} peak={peak:?} first={marks:?}",button.class);
                if phase == 1 {
                    assert!(panel(ph, action).is_none());
                } else {
                    let win = panel(ph, action).expect("popup disappeared");
                    assert!(wrect(win)
                        .unwrap()
                        .inside(work_area(if phase == 2 { ph } else { bar }).unwrap()));
                    if phase == 2 {
                        assert!(invoke(ph, button));
                        assert!(wait_hidden(win));
                    }
                }
                std::thread::sleep(Duration::from_millis(360));
            }
        }
    }
}

#[test]
fn narrow_tip_match() {
    let button = Rect {
        left: 2289,
        top: 1380,
        right: 2344,
        bottom: 1440,
    };
    let tip = Rect {
        left: 2113,
        top: 1244,
        right: 2520,
        bottom: 1375,
    };
    let valid = 0x08200000;
    assert!(passive_tip(tip, button, 920, valid));
    assert!(!passive_tip(tip, button, 220, valid));
    assert!(!passive_tip(tip, button, 1700, valid));
    assert!(!passive_tip(tip, button, 920, 0x00200000));
    assert!(!passive_tip(
        Rect {
            left: 2100,
            right: 2350,
            ..tip
        },
        button,
        920,
        valid
    ));
    assert!(!passive_tip(
        Rect {
            bottom: 1360,
            ..tip
        },
        button,
        920,
        valid
    ));
}

// Passive, bounded observation of a running release. Mouse button state is
// read only over the mirror and adjacent clock. Never store coordinates or frames.
#[test]
#[ignore]
fn hold_probe() {
    unsafe {
        SetProcessDpiAwarenessContext(-4);
        let h = FindWindowW(wide("IrisTrayMirrorOverlayV1").as_ptr(), std::ptr::null());
        let r = wrect(h).unwrap();
        let bar = GetWindow(h, 4);
        let w = (r.h() * 2 / 3).min(r.w());
        let d = Dib::new(w, r.h()).unwrap();
        let t = Instant::now();
        let mut pressed = None::<(Instant, &str)>;
        let mut until = t;
        let mut n = 0;
        let mut empty = 0;
        let mut hidden = 0;
        let mut covered = 0;
        let mut holds = 0;
        let mut longest = 0;
        let mut down_samples = 0;
        let mut sampled = 0;
        while t.elapsed().as_secs() < 120 {
            let Some(r) = wrect(h) else { break };
            let mut p = Point::default();
            let here = GetCursorPos(&mut p) != 0
                && wrect(bar).is_some_and(|b| b.contains(p.x, p.y))
                && p.x >= r.left;
            let down = here && GetAsyncKeyState(1) < 0;
            if down && pressed.is_none() {
                let tag = if p.x >= r.right {
                    "clock area"
                } else if p.x < r.left + w {
                    "arrow"
                } else {
                    "mirror"
                };
                pressed = Some((Instant::now(), tag));
            }
            if !down {
                if let Some((at, tag)) = pressed.take() {
                    let ms = at.elapsed().as_millis();
                    println!("{tag} down {ms}ms");
                    holds += (ms >= 1000) as usize;
                    longest = longest.max(ms);
                    until = Instant::now() + Duration::from_secs(2);
                }
            }
            if !here && Instant::now() > until {
                std::thread::sleep(Duration::from_millis(12));
                continue;
            }
            n += 1;
            down_samples += down as usize;
            hidden += (!visible_shell(h)) as usize;
            let top = GetAncestor(
                WindowFromPoint(Point {
                    x: r.left + w / 2,
                    y: r.top + r.h() / 2,
                }),
                2,
            );
            covered += (top == bar) as usize;
            let dc = GetDC(0);
            let ok = BitBlt(d.dc, 0, 0, w, r.h(), dc, r.left, r.top, 0x40cc0020);
            ReleaseDC(0, dc);
            GdiFlush();
            if ok != 0 {
                sampled += 1;
                let pix = std::slice::from_raw_parts(d.bits, d.len);
                let bg = pix[(w * r.h() / 5 * 4 + 1) as usize];
                let count = pix
                    .chunks_exact(4)
                    .enumerate()
                    .filter(|(i, p)| {
                        let y = *i / w as usize;
                        y >= r.h() as usize / 4
                            && y < r.h() as usize * 3 / 4
                            && p[1].abs_diff(bg) > 65
                    })
                    .count();
                empty += (count < 6) as usize;
            }
            if holds >= 2 && !down && Instant::now() >= until {
                break;
            }
            std::thread::sleep(Duration::from_millis(4));
        }
        println!("holds={holds} longest={longest}ms samples={n} down={down_samples} sampled={sampled} hidden={hidden} empty={empty} covered_by_bar={covered}");
        assert!(sampled > 0 && holds > 0, "physical hold not observed");
        assert_eq!(hidden + empty + covered, 0);
    }
}
#[test]
#[ignore]
fn bars_geometry() {
    unsafe {
        SetProcessDpiAwarenessContext(-4);
        unsafe extern "system" fn child(h: H, _: H) -> B {
            if IsWindowVisible(h) != 0 {
                println!("{} {:?}", cls(h), wrect(h));
            }
            1
        }
        let (ph, b, t) = primary().unwrap();
        println!("primary {b:?} tray {t:?}");
        let mut bars = Vec::<H>::new();
        EnumWindows(enum_secondary, &mut bars as *mut _ as H);
        let (_co, a) = open_automation().unwrap();
        for h in bars {
            let br = wrect(h).unwrap();
            println!("secondary {br:?}");
            EnumChildWindows(h, child, 0);
            let start = Instant::now();
            let c = read_bar(&a, h, br).unwrap().0;
            println!("clock {c:?} query {:?}", start.elapsed());
        }
        println!("tray {} primary {}", t.w(), ph);
    }
}
#[test]
fn clock_guard_reserves_and_releases() {
    let secondary = Rect {
        left: -2560,
        top: 1380,
        right: 0,
        bottom: 1440,
    };
    let small = Rect {
        left: 2245,
        right: 2560,
        ..secondary
    };
    let bell = Rect {
        left: 2210,
        ..small
    };
    assert_eq!(guarded_edge(secondary, -91, small, Some(bell)), -126);
    assert_eq!(guarded_edge(secondary, -126, bell, Some(small)), -126);
    assert_eq!(guarded_edge(secondary, -91, small, Some(small)), -91);
    assert_eq!(
        guarded_edge(
            Rect {
                top: 1392,
                ..secondary
            },
            -73,
            small,
            Some(bell)
        ),
        -101
    );
    assert_eq!(guarded_edge(secondary, -126, bell, None), -126);
}
// Launch a temporary borderless test window on the secondary display.
// This checks the running release and never opens a user's documents.
#[test]
#[ignore]
fn fullscreen_probe() {
    unsafe {
        SetProcessDpiAwarenessContext(-4);
        let h = FindWindowW(wide("IrisTrayMirrorOverlayV1").as_ptr(), std::ptr::null());
        assert!(h != 0 && visible_shell(h));
        let m = monitor_rect(GetWindow(h, 4)).unwrap();
        let demo = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            wide("STATIC").as_ptr(),
            wide("IrisMirror fullscreen test").as_ptr(),
            WS_POPUP | 4,
            m.left,
            m.top,
            m.w(),
            m.h(),
            0,
            0,
            GetModuleHandleW(std::ptr::null()),
            null_mut(),
        );
        assert_ne!(demo, 0);
        let start = Instant::now();
        ShowWindow(demo, SW_SHOWNOACTIVATE);
        let mut hidden_at = None;
        let mut active = false;
        let mut returned = false;
        while start.elapsed() < Duration::from_millis(650) {
            pump(3);
            active |= GetForegroundWindow() == demo;
            if !visible_shell(h) {
                hidden_at.get_or_insert(start.elapsed());
            } else if hidden_at.is_some() {
                returned = true;
            }
        }
        DestroyWindow(demo);
        let end = Instant::now();
        while !visible_shell(h) && end.elapsed() < Duration::from_secs(2) {
            pump(4);
        }
        println!("fullscreen {m:?}, foreground={active} hidden after {hidden_at:?}, premature return={returned} restored after {:?}", end.elapsed());
        assert!(
            hidden_at.is_some_and(|t| t < Duration::from_millis(250))
                && !returned
                && visible_shell(h)
        );
    }
}

// Exercise a native calendar transition and measure the actual clock edge.
#[test]
#[ignore]
fn clock_probe_live() {
    unsafe {
        SetProcessDpiAwarenessContext(-4);
        let h = FindWindowW(wide("IrisTrayMirrorOverlayV1").as_ptr(), std::ptr::null());
        assert!(h != 0 && visible_shell(h));
        let bar = GetWindow(h, 4);
        let (_co, a) = open_automation().unwrap();
        assert!(notification_center().is_none());
        let (ph, _, _) = primary().unwrap();
        assert!(PANELS.iter().all(|&a| panel(ph, a).is_none()));
        let mut failed = false;
        for i in 0..3 {
            if i == 1 {
                assert!(toggle_clock(bar, None));
            }
            if i == 2 {
                let (n, owner) = notification_center().unwrap();
                println!("calendar on target={}", owner == bar);
                assert!(toggle_clock(owner, Some(n)));
            }
            let start = Instant::now();
            let mut last = None;
            let mut count = 0;
            let mut overlap = 0;
            let mut missing = 0;
            while start.elapsed() < Duration::from_millis(if i == 0 { 250 } else { 1600 }) {
                if let Some((c, _)) = read_bar(&a, bar, wrect(bar).unwrap()) {
                    let r = wrect(h).unwrap();
                    let pair = (c.left, r.right, primary().unwrap().2.w());
                    if last != Some(pair) {
                        println!(
                            "phase {i} {:?} clock/overlay/primary width {pair:?}",
                            start.elapsed()
                        );
                        last = Some(pair);
                    }
                    count += 1;
                    overlap += (r.right > c.left) as usize;
                    missing += (!visible_shell(h)) as usize;
                }
                std::thread::sleep(Duration::from_millis(12));
            }
            println!("phase {i} count={count} overlap={overlap} missing={missing}");
            failed |= count == 0 || overlap > 0 || missing > 0;
        }
        assert!(!failed);
    }
}
