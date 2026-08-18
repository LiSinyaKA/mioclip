//! Visual check of the real bar and tooltip: show near a known point, park
//! the mouse over a button, then move it away. Cycles icon sets.

use std::cell::Cell;
use std::rc::Rc;

use flyclip_core::{Anchor, Place};
use flyclip_ui::{Bar, BarEntry, Icon, Tooltip};
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, SetCursorPos};

fn entries(variant: usize) -> Vec<BarEntry> {
    let e = |title: &str, icon: Option<Icon>| BarEntry {
        title: title.into(),
        icon,
        builtin: true,
    };
    match variant % 3 {
        0 => vec![
            e("复制", Some(Icon::Copy)),
            e("搜索", Some(Icon::Search)),
            e("打开链接", Some(Icon::Link)),
            e("发邮件", Some(Icon::Mail)),
            e("大写", Some(Icon::Upper)),
            e("小写", Some(Icon::Lower)),
        ],
        1 => vec![e("复制", Some(Icon::Copy))],
        _ => {
            let mut v = vec![e("复制", Some(Icon::Copy)), e("搜索", Some(Icon::Search))];
            v.push(BarEntry {
                title: "翻译成英文".into(),
                icon: None,
                builtin: false,
            });
            v.push(BarEntry {
                title: "查快递".into(),
                icon: None,
                builtin: false,
            });
            v
        }
    }
}

fn main() {
    tracing_subscriber::fmt::init();
    gpui_platform::application()
        .with_assets(flyclip_ui::assets::Assets)
        .run(|cx| {
            let mut bar = Bar::open(cx).expect("bar opens");
            let tooltip = Tooltip::open(cx).expect("tooltip opens");

            // The bar's on-screen rectangle, mirrored for the hover callback —
            // in the app this reads straight off the frame's bar.
            let rect = Rc::new(Cell::new((-32000, -32000, 0, 0)));

            // The same hover wiring the app installs.
            let tip = tooltip.clone();
            let hover_rect = rect.clone();
            bar.view().update(cx, |view, _| {
                view.set_on_hover(Box::new(move |title, cx| match title {
                    Some(title) => tip.show_below(hover_rect.get(), &title, cx),
                    None => tip.hide(),
                }));
            });

            let mut variant = 0usize;
            cx.spawn(async move |cx| {
                loop {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(4000))
                        .await;
                    let items = entries(variant);
                    variant += 1;
                    let _ = cx.update(|cx| bar.set_actions(items, cx));

                    // Park the mouse first so the bar lands at a known place.
                    unsafe { SetCursorPos(900, 500).ok().expect("set cursor") };
                    std::thread::sleep(std::time::Duration::from_millis(40));
                    let mut cursor = POINT::default();
                    unsafe {
                        let _ = GetCursorPos(&mut cursor);
                    };
                    bar.show_at(Anchor::at(
                        flyclip_core::Point::new(cursor.x, cursor.y),
                        Place::Below,
                    ));
                    rect.set(bar.placed_rect());
                    println!("shown; placed={:?}", bar.placed_rect());

                    // Hover a button, then leave.
                    std::thread::sleep(std::time::Duration::from_millis(500));
                    let (x, y, _w, h) = bar.placed_rect();
                    unsafe { SetCursorPos(x + 50, y + h / 2).ok().expect("hover move") };
                    println!("hovering at ({},{})", x + 50, y + h / 2);
                    std::thread::sleep(std::time::Duration::from_millis(2500));

                    unsafe { SetCursorPos(900, 680).ok().expect("move away") };
                    std::thread::sleep(std::time::Duration::from_millis(600));
                    tooltip.hide();
                    bar.hide();
                    println!("hidden");
                }
            })
            .detach();
        });
}
