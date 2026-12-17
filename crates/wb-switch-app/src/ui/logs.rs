//! 日志页：切换历史。

use eframe::egui::{self, RichText};

use crate::app::{App, Level, Status};
use crate::ui::{self, Palette};
use wb_switch_core::modules::config::{backup_dir, fmt_ts, store_dir};

pub fn page(app: &mut App, ui: &mut egui::Ui) {
    let p = Palette::for_ui(ui);
    ui.horizontal(|ui| {
        ui.label(RichText::new("切换记录").size(16.0).strong().color(p.text));
        ui::pill(ui, &format!("{} 条", app.logs.len()), p.muted, p.control_bg);
        ui.label(
            RichText::new("最多显示最近 200 条")
                .size(11.5)
                .color(p.faint),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui::ghost_button(ui, "打开备份目录").clicked() {
                let _ = wb_switch_core::modules::process::reveal_dir(&backup_dir());
            }
            let can_clear = !app.logs.is_empty();
            if ui
                .add_enabled_ui(can_clear, |ui| ui::ghost_button(ui, "清空"))
                .inner
                .clicked()
            {
                match app.store.clear_logs() {
                    Ok(()) => {
                        app.status = Status::new("日志已清空", Level::Ok);
                        app.refresh();
                    }
                    Err(error) => app.status = Status::new(error, Level::Err),
                }
            }
        });
    });
    ui.add_space(10.0);

    if app.logs.is_empty() {
        ui.add_space(36.0);
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new("还没有切换记录")
                    .size(14.5)
                    .strong()
                    .color(p.muted),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new("切换账号后，成功 / 失败与备份路径会记录在这里")
                    .size(12.0)
                    .color(p.faint),
            );
        });
        return;
    }

    let logs = app.logs.clone();
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for log in &logs {
                egui::Frame::new()
                    .fill(p.surface)
                    .stroke(egui::Stroke::new(1.0_f32, p.border))
                    .corner_radius(12.0)
                    .inner_margin(egui::Margin::symmetric(14, 10))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal_wrapped(|ui| {
                            let (fg, text) = if log.ok {
                                (ui::OK, "成功")
                            } else {
                                (ui::DANGER, "失败")
                            };
                            ui::pill(ui, text, fg, ui::soft(fg, p));
                            ui.label(
                                RichText::new(&log.account_name)
                                    .size(13.5)
                                    .strong()
                                    .color(p.text),
                            )
                            .on_hover_text(format!("账号 id：{}", log.account_id));
                            ui::variant_badge(ui, p, log.variant);
                            ui.label(RichText::new(&log.message).size(12.0).color(p.muted));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.label(
                                        RichText::new(fmt_ts(log.at)).size(11.5).color(p.faint),
                                    );
                                },
                            );
                        });
                        if let Some(backup) = &log.backup_path {
                            ui.add_space(2.0);
                            ui.label(
                                RichText::new(format!("备份 {backup}"))
                                    .size(11.0)
                                    .color(p.faint),
                            );
                        }
                    });
                ui.add_space(8.0);
            }
            ui.add_space(4.0);
            ui.label(
                RichText::new(format!("数据目录：{}", store_dir().display()))
                    .size(11.5)
                    .color(p.faint),
            );
        });
}
