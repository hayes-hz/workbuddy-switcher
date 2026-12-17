//! 设置页：外观、切换行为、客户端路径、数据位置与版本检查。

use eframe::egui::{self, RichText};

use crate::app::{App, Dialog, ThemeMode};
use crate::ui::{self, Palette};
use wb_switch_core::modules::auth_file;
use wb_switch_core::modules::config::{backup_dir, db_path, store_dir};
use wb_switch_core::modules::process;
use wb_switch_core::modules::update::{self, REPO};
use wb_switch_core::modules::variant::Variant;

pub fn page(app: &mut App, ui: &mut egui::Ui) {
    let p = Palette::for_ui(ui);
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            appearance(app, ui, p);
            ui.add_space(12.0);
            switch_settings(app, ui, p);
            ui.add_space(12.0);
            client_paths(app, ui, p);
            ui.add_space(12.0);
            paths(app, ui, p);
            ui.add_space(12.0);
            version(app, ui, p);
            ui.add_space(12.0);
            about(app, ui, p);
            ui.add_space(8.0);
        });
}

fn section_title(ui: &mut egui::Ui, p: Palette, title: &str, hint: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).size(15.0).strong().color(p.text));
        if !hint.is_empty() {
            ui.label(RichText::new(hint).size(11.5).color(p.faint));
        }
    });
}

fn appearance(app: &mut App, ui: &mut egui::Ui, p: Palette) {
    ui::card(p).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        section_title(ui, p, "外观", "界面主题");
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            for mode in ThemeMode::ALL {
                if ui::nav_tab(ui, p, app.theme == mode, mode.label()).clicked() {
                    app.set_theme(ui.ctx(), mode);
                }
            }
        });
        ui.add_space(4.0);
        ui.label(
            RichText::new("默认跟随系统；窗口大小与位置会自动记住。")
                .size(11.5)
                .color(p.faint),
        );
    });
}

fn switch_settings(app: &mut App, ui: &mut egui::Ui, p: Palette) {
    ui::card(p).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        section_title(ui, p, "切换行为", "「切换」弹窗的默认勾选");
        ui.add_space(6.0);
        let mut close = app.auto_close;
        let mut launch = app.auto_launch;
        let mut backup = app.backup;

        if ui
            .checkbox(&mut close, RichText::new("写入前关闭客户端").size(13.0))
            .on_hover_text("不关闭时，客户端退出会把旧登录态写回，切换可能不生效")
            .changed()
        {
            app.auto_close = close;
            app.persist_setting("auto_close", close);
        }
        if ui
            .checkbox(
                &mut backup,
                RichText::new("覆盖前备份当前认证文件").size(13.0),
            )
            .on_hover_text(format!("备份保存到 {}", backup_dir().display()))
            .changed()
        {
            app.backup = backup;
            app.persist_setting("backup", backup);
        }
        if ui
            .checkbox(
                &mut launch,
                RichText::new("写入后重新启动客户端").size(13.0),
            )
            .changed()
        {
            app.auto_launch = launch;
            app.persist_setting("auto_launch", launch);
        }
        ui.add_space(2.0);
        ui.label(
            RichText::new("以上为「切换」弹窗的默认勾选状态，可按次调整。")
                .size(11.5)
                .color(p.faint),
        );
    });
}

fn client_paths(app: &mut App, ui: &mut egui::Ui, p: Palette) {
    ui::card(p).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        section_title(ui, p, "客户端路径", "切换后用于重新启动客户端");
        ui.label(
            RichText::new("留空时自动探测：旧版 workbuddy_exe.json → 常见安装目录 → 注册表。")
                .size(11.5)
                .color(p.faint),
        );
        ui.add_space(6.0);
        let mut edits = [app.exe_inputs[0].clone(), app.exe_inputs[1].clone()];
        let mut save: Option<(usize, String)> = None;
        for (index, variant) in Variant::ALL.into_iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(RichText::new(variant.label()).size(12.0).color(p.muted));
                egui::Frame::new()
                    .fill(p.surface_alt)
                    .stroke(egui::Stroke::new(1.0_f32, p.border))
                    .corner_radius(9.0)
                    .inner_margin(egui::Margin::symmetric(10, 5))
                    .show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut edits[index])
                                .frame(false)
                                .desired_width(320.0)
                                .hint_text("留空 = 自动探测"),
                        );
                    });
                if ui::ghost_button(ui, "探测").clicked() {
                    edits[index] = process::find_exe(variant)
                        .map(|path| path.display().to_string())
                        .unwrap_or_default();
                }
                if ui::ghost_button(ui, "保存").clicked() {
                    save = Some((index, edits[index].clone()));
                }
            });
        }
        if let Some((index, value)) = save {
            app.exe_inputs = [edits[0].clone(), edits[1].clone()];
            app.save_exe_path(Variant::ALL[index], &value);
        }
    });
}

fn path_row(ui: &mut egui::Ui, p: Palette, key: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(80.0, 18.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.label(RichText::new(key).size(11.5).color(p.faint));
            },
        );
        ui.add(
            egui::Label::new(RichText::new(value).size(11.5).color(p.muted).monospace())
                .wrap_mode(egui::TextWrapMode::Truncate),
        )
        .on_hover_text(value);
    });
}

fn paths(_app: &mut App, ui: &mut egui::Ui, p: Palette) {
    ui::card(p).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        section_title(ui, p, "数据位置", "");
        ui.add_space(4.0);
        path_row(ui, p, "数据库", &db_path().display().to_string());
        path_row(ui, p, "备份目录", &backup_dir().display().to_string());
        for variant in Variant::ALL {
            path_row(
                ui,
                p,
                &format!("{}登录态", variant.label()),
                &auth_file::auth_path(variant).display().to_string(),
            );
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui::ghost_button(ui, "打开数据目录").clicked() {
                let _ = wb_switch_core::modules::process::reveal_dir(&store_dir());
            }
            if ui::ghost_button(ui, "打开认证目录").clicked() {
                let _ = wb_switch_core::modules::process::reveal_dir(&Variant::Cn.auth_dir());
            }
        });
        ui.add_space(2.0);
        ui.label(
            RichText::new("可用环境变量 WB_SWITCHER_HOME / WB_SWITCHER_DB 覆盖路径。")
                .size(11.5)
                .color(p.faint),
        );
    });
}

fn version(app: &mut App, ui: &mut egui::Ui, p: Palette) {
    ui::card(p).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        section_title(ui, p, "版本", "只做提示，不自动下载替换");
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("当前版本").size(11.5).color(p.faint));
            ui::pill(
                ui,
                &format!("v{}", update::CURRENT_VERSION),
                ui::ACCENT,
                p.accent_soft,
            );
            ui.label(RichText::new("仓库").size(11.5).color(p.faint));
            ui.label(RichText::new(REPO).size(12.0).color(p.muted).monospace());
            ui.label(RichText::new("上次检查").size(11.5).color(p.faint));
            ui.label(
                RichText::new(app.last_checked_text())
                    .size(12.0)
                    .color(p.muted),
            );
        });

        if let Some(latest) = &app.update.latest {
            let newer = update::is_newer(&latest.tag, update::CURRENT_VERSION);
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("远端版本").size(11.5).color(p.faint));
                ui.label(RichText::new(&latest.tag).size(12.0).color(p.muted));
                if newer {
                    ui::pill(ui, "有新版本", ui::WARN, ui::soft(ui::WARN, p));
                } else {
                    ui::pill(ui, "已是最新", ui::OK, ui::soft(ui::OK, p));
                }
                if latest.source == "tag" {
                    ui.label(RichText::new("（来自 Tags）").size(11.0).color(p.faint));
                }
                if !latest.published_at.is_empty() {
                    ui.label(
                        RichText::new(format!("发布于 {}", latest.published_at))
                            .size(11.0)
                            .color(p.faint),
                    );
                }
            });
            if !latest.notes.is_empty() {
                ui.add(
                    egui::Label::new(RichText::new(&latest.notes).size(11.5).color(p.muted))
                        .wrap_mode(egui::TextWrapMode::Truncate),
                )
                .on_hover_text(&latest.notes);
            }
        }
        if let Some(error) = &app.update.error {
            ui.colored_label(ui::DANGER, error);
        }

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let busy = app.job.is_some();
            if ui
                .add_enabled_ui(!busy, |ui| ui::ghost_button(ui, "检查更新"))
                .inner
                .clicked()
            {
                app.check_update();
            }
            if ui::ghost_button(ui, "打开发布页").clicked() {
                let _ = process::open_url(&format!("https://github.com/{REPO}/releases"));
            }
        });
    });
}

fn about(app: &mut App, ui: &mut egui::Ui, p: Palette) {
    ui::card(p).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        section_title(ui, p, "关于", "");
        ui.add_space(4.0);
        ui.label(
            RichText::new(
                "wb-switcher 是 Rust + egui + SQLite 的独立重写实现，单 exe、无 WebView。\n\
                 只在本机读写 WorkBuddy 的登录态文件，不联网上传任何凭据。\n\
                 原创图标与二开优化说明见 README 的「二开优化」章节。",
            )
            .size(12.0)
            .color(p.muted),
        );
        ui.add_space(6.0);
        if ui::ghost_button(ui, "查看详情").clicked() {
            app.dialog = Dialog::About;
        }
    });
}
