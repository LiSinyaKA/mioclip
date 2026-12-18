//! Statistics page matching `src/ui/Statistics.tsx`.

use std::rc::Rc;

use nsh_base::{
    plot::{
        AxisPlacement, BandScale, BarCornerRadii, Scale, TickFormat, bar, grid, plot, plot_axis,
    },
    theme,
};
use nsh_core::element::{RowAccessor, Rows};
use nsh_core::geometry::{Percentage, Points};
use nsh_core::prelude::*;

use crate::{
    backend::{AppBackend, AppSnapshot, ExtensionItem, UsageReport},
    i18n::{english, t_owned, tr},
    ui::{
        controls::{SegmentedOption, apple_segmented},
        extensions::extension_glyph,
        icons::IconName,
        surface::{apple_card, apple_card_plain_spaced, text_muted, text_primary},
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum ChartMetric {
    #[default]
    Popups,
    Runs,
}

impl ChartMetric {
    fn as_str(self) -> &'static str {
        match self {
            Self::Popups => "popups",
            Self::Runs => "runs",
        }
    }
}

pub fn statistics_page<F>(
    backend: Rc<dyn AppBackend>,
    get_snapshot: F,
    refresh_tick: Signal<u64>,
) -> impl IntoElement
where
    F: Fn() -> AppSnapshot + Clone + 'static,
{
    let range = signal(SharedString::from("today"));
    let metric = signal(ChartMetric::Popups);
    let hover_idx = signal(None::<usize>);

    view()
        .gap(px(12.0))
        // Top range selector + retention note
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .flex_wrap()
                .child(dynamic(move || {
                    let _ = crate::i18n::language();
                    untracked(move || {
                        apple_segmented(
                            true,
                            Some(308.0),
                            vec![
                                SegmentedOption::new("today", t_owned("今天")),
                                SegmentedOption::new("7d", t_owned("近 7 天")),
                                SegmentedOption::new("30d", t_owned("近 30 天")),
                                SegmentedOption::new("6m", t_owned("近 6 个月")),
                            ],
                            move || range.get(),
                            || false,
                            move |next| {
                                hover_idx.set(None);
                                range.set(SharedString::from(next.to_owned()));
                            },
                        )
                    })
                }))
                .child(
                    text(|| t_owned("自动保留近 6 个月"))
                        .text_size(px(11.5))
                        .text_color(text_muted),
                ),
        )
        // Dynamic report body
        .child(dynamic(move || {
            let _ = refresh_tick.get();
            let r = range.get();
            let snap = get_snapshot();
            let _ = crate::i18n::language();
            let backend = backend.clone();
            untracked(move || {
                let en = english();
                let report: UsageReport = backend.usage_stats(r.as_ref());

                let rate = if report.popups == 0 {
                    "0%".to_owned()
                } else {
                    let pct = ((report.runs as f64 / report.popups as f64) * 100.0)
                        .round()
                        .clamp(0.0, 999.0);
                    format!("{pct:.0}%")
                };
                let span = report.days_span.max(1) as f64;
                let format_avg = |total: u64| {
                    let avg = total as f64 / span;
                    if avg >= 10.0 {
                        format!("{avg:.0}")
                    } else if avg >= 1.0 {
                        format!("{avg:.1}")
                    } else {
                        format!("{avg:.2}")
                    }
                };

                let mut ranked: Vec<(&ExtensionItem, u64)> = snap
                    .extensions
                    .iter()
                    .filter(|e| {
                        !e.separator
                            && (e.enabled || report.extensions.get(&e.id).copied().unwrap_or(0) > 0)
                    })
                    .map(|entry| {
                        let count = report.extensions.get(&entry.id).copied().unwrap_or(0);
                        (entry, count)
                    })
                    .collect();
                ranked.sort_by_key(|a| std::cmp::Reverse(a.1));
                let max_ext_count = ranked.iter().map(|(_, c)| *c).max().unwrap_or(1).max(1);

                let top_name = ranked
                    .first()
                    .filter(|(_, c)| *c > 0)
                    .map(|(e, _)| t_owned(&e.name).to_string())
                    .unwrap_or_else(|| t_owned("暂无").to_string());

                let is_today = r.as_ref() == "today";

                let kpi_strip = view()
                    .flex_row()
                    .items_center()
                    .rounded(px(10.0))
                    .px_4()
                    .py_3()
                    .bg(AdaptiveColor::new(
                        rgb(0x000000).opacity(0.028),
                        rgb(0xFFFFFF).opacity(0.045),
                    ))
                    .child(kpi_col(
                        "stats-popups",
                        t_owned("弹出次数"),
                        report.popups.to_string(),
                        (!is_today)
                            .then(|| format!("{} {}", t_owned("日均"), format_avg(report.popups))),
                    ))
                    .child(kpi_sep())
                    .child(kpi_col(
                        "stats-runs",
                        t_owned("扩展调用"),
                        report.runs.to_string(),
                        (!is_today)
                            .then(|| format!("{} {}", t_owned("日均"), format_avg(report.runs))),
                    ))
                    .child(kpi_sep())
                    .child(kpi_col("stats-rate", t_owned("动作转化率"), rate, None))
                    .child(kpi_sep())
                    .child(
                        view()
                            .test_id("stats-top")
                            .flex_1()
                            .min_w(px(0.0))
                            .gap(px(2.0))
                            .child(
                                text(|| t_owned("最常使用"))
                                    .text_size(px(11.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(text_muted),
                            )
                            .child(
                                text(top_name)
                                    .text_size(px(16.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(text_primary)
                                    .number_of_lines(1),
                            ),
                    );

                let summary_body =
                    view()
                        .gap(px(12.0))
                        .child(kpi_strip)
                        .child((report.popups > 0).then(|| {
                            view()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .px_1()
                                .child(
                                    text(|| t_owned("触发来源"))
                                        .text_size(px(11.5))
                                        .text_color(text_muted),
                                )
                                .child(
                                    text(format!(
                                        "{} {}  ·  {} {}  ·  {} {}",
                                        t_owned("划词弹出"),
                                        report.triggers.sel,
                                        t_owned("长按粘贴"),
                                        report.triggers.hold,
                                        t_owned("快捷键"),
                                        report.triggers.key,
                                    ))
                                    .text_size(px(11.5))
                                    .text_color(text_muted),
                                )
                        }));

                view()
                    .gap(px(12.0))
                    .child(apple_card_plain_spaced(12.0, summary_body))
                    .child(render_trend_card(&report, r.as_ref(), metric, hover_idx))
                    .child(apple_card(
                        t_owned("扩展使用排行"),
                        None::<SharedString>,
                        Some(IconName::Layers),
                        None,
                        None,
                        {
                            if ranked.is_empty() {
                                text(|| t_owned("暂无扩展使用记录"))
                                    .py_1()
                                    .text_size(px(12.5))
                                    .text_color(text_muted)
                                    .into_element()
                            } else {
                                let mut body = view().test_id("stats-extensions");
                                for (idx, (entry, count)) in ranked.into_iter().enumerate() {
                                    let bar_pct = if count > 0 {
                                        (((count as f32 / max_ext_count as f32) * 100.0).round()
                                            / 100.0)
                                            .clamp(0.05, 1.0)
                                    } else {
                                        0.0
                                    };
                                    let run_share = ((count as f64 / report.runs.max(1) as f64)
                                        * 100.0)
                                        .round()
                                        .clamp(0.0, 100.0);
                                    let count_lbl = if en {
                                        count.to_string()
                                    } else {
                                        format!("{count} 次")
                                    };

                                    body = body.child(
                                        view()
                                            .child((idx > 0).then(|| {
                                                view().ml(px(38.0)).h(px(1.0)).bg(
                                                    AdaptiveColor::new(
                                                        rgb(0x000000).opacity(0.055),
                                                        rgb(0xFFFFFF).opacity(0.07),
                                                    ),
                                                )
                                            }))
                                            .child(
                                                view()
                                                    .min_h(px(38.0))
                                                    .flex_row()
                                                    .items_center()
                                                    .gap(px(10.0))
                                                    .py(px(6.0))
                                                    .child(
                                                        view()
                                                            .w(px(28.0))
                                                            .h(px(28.0))
                                                            .rounded(px(7.0))
                                                            .items_center()
                                                            .justify_center()
                                                            .bg(AdaptiveColor::new(
                                                                rgb(0x000000).opacity(0.045),
                                                                rgb(0xFFFFFF).opacity(0.09),
                                                            ))
                                                            .child(extension_glyph(
                                                                entry,
                                                                count > 0 || entry.enabled,
                                                                14.0,
                                                            )),
                                                    )
                                                    .child(
                                                        text(t_owned(&entry.name))
                                                            .flex_1()
                                                            .min_w(px(0.0))
                                                            .text_size(px(13.0))
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(text_primary)
                                                            .number_of_lines(1),
                                                    )
                                                    .child((report.runs > 0).then(|| {
                                                        view()
                                                            .flex_row()
                                                            .items_center()
                                                            .gap(px(10.0))
                                                            .child(
                                                                view()
                                                                    .w(px(140.0))
                                                                    .h(px(5.0))
                                                                    .rounded_full()
                                                                    .overflow_hidden()
                                                                    .bg(AdaptiveColor::new(
                                                                        rgb(0x000000).opacity(0.06),
                                                                        rgb(0xFFFFFF).opacity(0.09),
                                                                    ))
                                                                    .child(
                                                                        view()
                                                                            .h_full()
                                                                            .w(relative(bar_pct))
                                                                            .rounded_full()
                                                                            .bg(move || {
                                                                                theme().primary
                                                                            }),
                                                                    ),
                                                            )
                                                            .child(
                                                                text(format!("{run_share:.0}%"))
                                                                    .w(px(34.0))
                                                                    .text_right()
                                                                    .text_size(px(11.0))
                                                                    .text_color(text_muted),
                                                            )
                                                    }))
                                                    .child(
                                                        text(count_lbl)
                                                            .min_w(px(48.0))
                                                            .text_right()
                                                            .text_size(px(13.0))
                                                            .font_weight(if count > 0 {
                                                                FontWeight::SEMIBOLD
                                                            } else {
                                                                FontWeight::NORMAL
                                                            })
                                                            .text_color(move || {
                                                                if count > 0 {
                                                                    theme().foreground
                                                                } else {
                                                                    theme().muted_foreground
                                                                }
                                                            }),
                                                    ),
                                            ),
                                    );
                                }
                                body.into_element()
                            }
                        },
                    ))
            })
        }))
}

fn render_trend_card(
    report: &UsageReport,
    range_str: &str,
    metric: Signal<ChartMetric>,
    hover_idx: Signal<Option<usize>>,
) -> impl IntoElement {
    let buckets = report.buckets.clone();
    let buckets_hover = buckets.clone();
    let buckets_chart = buckets.clone();
    let range_owned = range_str.to_owned();
    let range_chart = range_owned.clone();

    let n = buckets.len();
    let popups_col: Vec<f64> = buckets.iter().map(|b| b.popups as f64).collect();
    let runs_col: Vec<f64> = buckets.iter().map(|b| b.runs as f64).collect();
    let domain_labels: Vec<SharedString> =
        (0..n).map(|i| SharedString::from(i.to_string())).collect();

    let rows = Rows::from_columns(
        n,
        [
            (SharedString::from("popups"), popups_col),
            (SharedString::from("runs"), runs_col),
        ],
    );

    let mut x_band = BandScale::default();
    x_band.domain = Some(domain_labels.into());
    x_band.padding_inner = Percentage(0.34);
    x_band.padding_outer = Percentage(0.16);
    x_band.max_band_width = Some(Points(28.0));

    let subtitle_fn = move || -> SharedString {
        if let Some(idx) = hover_idx.get()
            && let Some(b) = buckets_hover.get(idx)
        {
            return SharedString::from(format!(
                "{}  ·  {} {}  ·  {} {}",
                b.tooltip,
                t_owned("弹出"),
                b.popups,
                t_owned("调用"),
                b.runs,
            ));
        }
        SharedString::from(match range_owned.as_str() {
            "today" => tr("今日 24 小时弹出与调用分布", "Hourly activity across today"),
            "7d" => tr(
                "最近 7 天每日弹出与调用趋势",
                "Daily activity over the last 7 days",
            ),
            "30d" => tr(
                "最近 30 天每日弹出与调用趋势",
                "Daily activity over the last 30 days",
            ),
            _ => tr(
                "最近 6 个月按周汇总（共 26 周）",
                "Weekly activity over the last 6 months",
            ),
        })
    };

    let right_switch = apple_segmented(
        true,
        Some(140.0),
        vec![
            SegmentedOption::new("popups", t_owned("弹出")),
            SegmentedOption::new("runs", t_owned("调用")),
        ],
        move || SharedString::from(metric.get().as_str()),
        || false,
        move |next| {
            metric.set(if next == "runs" {
                ChartMetric::Runs
            } else {
                ChartMetric::Popups
            });
        },
    );

    let x_ticks: Vec<f64> = if n == 0 {
        Vec::new()
    } else {
        match range_chart.as_str() {
            "today" => [0_usize, 6, 12, 18, 23]
                .into_iter()
                .filter(|&i| i < n)
                .map(|i| i as f64)
                .collect(),
            "7d" => (0..n).map(|i| i as f64).collect(),
            "30d" => [0_usize, 7, 14, 21, 29]
                .into_iter()
                .filter(|&i| i < n)
                .map(|i| i as f64)
                .collect(),
            _ => {
                let last = n - 1;
                let mut v = vec![0.0];
                for cand in [last / 4, last / 2, (last * 3) / 4, last] {
                    let f = cand as f64;
                    if v.last().copied() != Some(f) {
                        v.push(f);
                    }
                }
                v
            }
        }
    };

    let chart_body = if buckets_chart.is_empty() {
        view()
            .h(px(140.0))
            .items_center()
            .justify_center()
            .child(
                text(|| t_owned("暂无扩展使用记录"))
                    .text_size(px(12.5))
                    .text_color(text_muted),
            )
            .into_element()
    } else {
        dynamic(move || {
            let cur_metric = metric.get();
            let buckets_inner = buckets_chart.clone();
            let buckets_axis = buckets_chart.clone();
            let rows_inner = rows.clone();
            let x_band_inner = x_band.clone();
            let x_ticks_inner = x_ticks.clone();
            untracked(move || {
                let raw_max = buckets_inner
                    .iter()
                    .map(|b| match cur_metric {
                        ChartMetric::Popups => b.popups,
                        ChartMetric::Runs => b.runs,
                    })
                    .max()
                    .unwrap_or(0) as f64;
                let nice_max = if raw_max <= 4.0 {
                    4.0
                } else {
                    let step = if raw_max <= 20.0 {
                        2.0
                    } else if raw_max <= 100.0 {
                        10.0
                    } else {
                        10_f64.powf(raw_max.log10().floor()) / 2.0
                    };
                    (raw_max / step).ceil() * step
                };
                let y_ticks = vec![0.0, nice_max / 2.0, nice_max];
                let field_name = cur_metric.as_str();
                let tick_format = TickFormat::from_fn(move |v, _| {
                    buckets_axis
                        .get(v.round() as usize)
                        .map(|b| SharedString::from(b.label.clone()))
                        .unwrap_or_default()
                });

                view()
                    .test_id("stats-chart")
                    .pl_8()
                    .pr_2()
                    .pt_2()
                    .pb_6()
                    .h(px(176.0))
                    .child(
                        plot()
                            .flex_1()
                            .data(rows_inner)
                            .x_scale(Scale::Band(x_band_inner))
                            .y_scale(Scale::Linear {
                                domain: Some([0.0, nice_max]),
                                reverse: false,
                            })
                            .on_hover_change(move |idx: &Option<u32>| {
                                hover_idx.set(idx.map(|i| i as usize));
                            })
                            .child(grid().y(Some(y_ticks.clone())).stroke_color(
                                AdaptiveColor::new(
                                    rgb(0x000000).opacity(0.06),
                                    rgb(0xFFFFFF).opacity(0.08),
                                ),
                            ))
                            .child(
                                plot_axis()
                                    .placement(AxisPlacement::Left)
                                    .tick_values(Some(y_ticks))
                                    .format(TickFormat::from_fn(|v, _| {
                                        SharedString::from(format!("{v:.0}"))
                                    }))
                                    .line_class("bg-black/[0.08] dark:bg-white/[0.10]")
                                    .label_class("text-[11px] text-muted-foreground pr-1.5"),
                            )
                            .child(
                                plot_axis()
                                    .placement(AxisPlacement::Bottom)
                                    .tick_values(Some(x_ticks_inner))
                                    .format(tick_format)
                                    .line_class("bg-black/[0.08] dark:bg-white/[0.10]")
                                    .label_class("text-[11px] text-muted-foreground pt-1.5"),
                            )
                            .child({
                                let mut radii = BarCornerRadii::default();
                                radii.top_left = Points(4.0);
                                radii.top_right = Points(4.0);
                                bar()
                                    .value(RowAccessor::Key(SharedString::from(field_name)))
                                    .fill_color(move || theme().primary)
                                    .inactive_opacity(Percentage(0.45))
                                    .corner_radii(radii)
                            }),
                    )
                    .into_element()
            })
        })
        .into_element()
    };

    apple_card(
        t_owned("趋势分析"),
        Some(subtitle_fn),
        Some(IconName::BarChart),
        None,
        Some(right_switch.into_element()),
        chart_body,
    )
}

fn kpi_col(test_id: &str, label: SharedString, value: String, hint: Option<String>) -> View {
    view()
        .test_id(test_id)
        .flex_1()
        .min_w(px(0.0))
        .gap(px(2.0))
        .child(
            text(label)
                .text_size(px(11.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(text_muted),
        )
        .child(
            view()
                .flex_row()
                .items_baseline()
                .gap_1()
                .child(
                    text(value)
                        .text_size(px(22.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .letter_spacing(px(-0.44))
                        .text_color(text_primary),
                )
                .child(hint.map(|h| {
                    text(h)
                        .text_size(px(11.0))
                        .text_color(text_muted)
                        .number_of_lines(1)
                })),
        )
}

fn kpi_sep() -> View {
    view().w(px(1.0)).h(px(32.0)).mx_3().bg(AdaptiveColor::new(
        rgb(0x000000).opacity(0.07),
        rgb(0xFFFFFF).opacity(0.09),
    ))
}
