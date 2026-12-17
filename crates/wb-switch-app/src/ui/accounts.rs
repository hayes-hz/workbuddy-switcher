//! 账号页：本机登录态、导入、列表与切换入口。

use eframe::egui::{self, RichText};

use crate::app::{App, CurrentSnapshot, Dialog, Level, Status};
use crate::ui::{self, Palette};
use wb_switch_core::modules::account::{Account, DisplayField};
use wb_switch_core::modules::auth_file;
use wb_switch_core::modules::config::{expiry_text, fmt_ts_opt};
use wb_switch_core::modules::variant::Variant;

/// 卡片上的操作，先收集、循环结束后再执行，避免与账号列表的借用冲突。
enum Action {
    Switch(String),
    Note(String),
    Delete(String, String),
    Display(String, DisplayField),
    CopyJson(String),
}

pub fn page(app: &mut App, ui: &mut egui::Ui) {
    let p = Palette::for_ui(ui);
    current_banner(app, ui, p);
    expiry_banner(app, ui, p);
    ui.add_space(10.0);
    toolbar(app, ui, p);
    ui.add_space(10.0);

    let list: Vec<Account> = app.visible_accounts().into_iter().cloned().collect();
    if list.is_empty() {
        empty_state(app, ui, p);
        return;
    }

    let mut action: Option<Action> = None;
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for account in &list {
                card(app, ui, p, account, &mut action);
                ui.add_space(10.0);
            }
            ui.add_space(4.0);
        });

    match action {
        Some(Action::Switch(id)) => {
            app.dialog = Dialog::Switch {
                id,
                close: app.auto_close,
                launch: app.auto_launch,
                backup: app.backup,
            };
        }
        Some(Action::Note(id)) => {
            let text = app
                .accounts
                .iter()
                .find(|account| account.id == id)
                .and_then(|account| account.note.clone())
                .unwrap_or_default();
            app.dialog = Dialog::Note { id, text };
        }
        Some(Action::Delete(id, title)) => {
            app.dialog = Dialog::Delete { id, title };
        }
        Some(Action::Display(id, field)) => {
            if let Err(error) = app.store.set_display_field(&id, field) {
                app.status = Status::new(error, Level::Err);
            } else {
                app.refresh();
            }
        }
        Some(Action::CopyJson(id)) => {
            if let Some(account) = app.accounts.iter().find(|account| account.id == id) {
                ui.ctx().copy_text(account.to_export_json().to_string());
                app.status = Status::new("已复制账号 JSON（含凭据）", Level::Ok);
            }
        }
        None => {}
    }
}

/// 顶部：本机当前登录态（两个档位并排的小卡片）。
fn current_banner(app: &App, ui: &mut egui::Ui, p: Palette) {
    ui::card(p).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("本机当前登录")
                    .size(12.5)
                    .strong()
                    .color(p.muted),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui::ghost_button(ui, "认证目录")
                    .on_hover_text(auth_file::auth_path(Variant::Cn).display().to_string())
                    .clicked()
                {
                    let _ = wb_switch_core::modules::process::reveal_dir(&Variant::Cn.auth_dir());
                }
            });
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            for variant in Variant::ALL {
                let snapshot = app.current_of(variant);
                current_tile(ui, p, variant, snapshot);
                ui.add_space(6.0);
            }
        });
    });
}

fn current_tile(ui: &mut egui::Ui, p: Palette, variant: Variant, snapshot: &CurrentSnapshot) {
    egui::Frame::new()
        .fill(p.surface_alt)
        .stroke(egui::Stroke::new(1.0_f32, p.border))
        .corner_radius(12.0)
        .inner_margin(egui::Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.set_width(280.0);
            ui.horizontal(|ui| {
                ui::variant_badge(ui, p, variant);
                if snapshot.present {
                    ui.label(
                        RichText::new(&snapshot.title)
                            .size(14.5)
                            .strong()
                            .color(p.text),
                    );
                    if snapshot.matched.is_none() {
                        ui::pill(ui, "未入库", ui::WARN, ui::soft(ui::WARN, p));
                    }
                } else {
                    ui.label(RichText::new("未登录").size(13.5).color(p.faint));
                }
            });
            ui.add_space(3.0);
            ui.horizontal(|ui| {
                if snapshot.present {
                    if let Some(uid) = &snapshot.uid {
                        // 昵称被客户端加密时标题就是 uid 前缀，不必再重复一遍完整 uid。
                        let short: String = uid.chars().take(8).collect();
                        if !snapshot.title.starts_with(&short) {
                            ui.label(
                                RichText::new(format!("uid {short}…"))
                                    .size(11.5)
                                    .color(p.faint),
                            )
                            .on_hover_text(uid);
                        }
                    }
                    ui::expiry_chip(ui, snapshot.expires_at);
                } else {
                    ui.label(
                        RichText::new("在该档位客户端登录后，点「导入本机登录」")
                            .size(11.5)
                            .color(p.faint),
                    );
                }
            });
        });
}

/// 账号库里有凭据过期或 7 天内到期时的汇总提醒条。
fn expiry_banner(app: &App, ui: &mut egui::Ui, p: Palette) {
    let (expired, soon) = app.expiry_summary();
    if expired == 0 && soon == 0 {
        return;
    }
    ui.add_space(8.0);
    let color = if expired > 0 { ui::DANGER } else { ui::WARN };
    let fg = ui::readable(color, p);
    let mut parts = Vec::new();
    if expired > 0 {
        parts.push(format!("{expired} 个账号凭据已过期"));
    }
    if soon > 0 {
        parts.push(format!("{soon} 个账号凭据 7 天内到期"));
    }
    egui::Frame::new()
        .fill(ui::soft(color, p))
        .corner_radius(10.0)
        .inner_margin(egui::Margin::symmetric(14, 8))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(parts.join("，"))
                        .size(12.5)
                        .strong()
                        .color(fg),
                );
                ui.label(
                    RichText::new("切换后可能需要在客户端重新登录")
                        .size(12.0)
                        .color(p.muted),
                );
            });
        });
}

fn toolbar(app: &mut App, ui: &mut egui::Ui, p: Palette) {
    ui.horizontal_wrapped(|ui| {
        if ui::ghost_button(ui, "导入本机登录")
            .on_hover_text("从当前 WorkBuddy 登录态读取账号（国内版）")
            .clicked()
        {
            app.import_local(Variant::Cn);
        }
        if ui::ghost_button(ui, "导入国际版")
            .on_hover_text("从 WorkBuddy AI 登录态读取账号")
            .clicked()
        {
            app.import_local(Variant::Ai);
        }
        if ui::ghost_button(ui, "粘贴导入").clicked() {
            app.dialog = Dialog::ImportJson {
                text: String::new(),
                error: None,
            };
        }
        let has_accounts = !app.accounts.is_empty();
        if ui
            .add_enabled_ui(has_accounts, |ui| ui::ghost_button(ui, "导出"))
            .inner
            .on_hover_text("导出全部账号为 JSON（含凭据）")
            .clicked()
        {
            let json = app.export_json();
            app.dialog = Dialog::Export { json };
        }

        ui.add_space(2.0);

        egui::Frame::new()
            .fill(p.surface_alt)
            .stroke(egui::Stroke::new(1.0_f32, p.border))
            .corner_radius(9.0)
            .inner_margin(egui::Margin::symmetric(10, 5))
            .show(ui, |ui| {
                let search = ui.add(
                    egui::TextEdit::singleline(&mut app.query)
                        .frame(false)
                        .desired_width(150.0)
                        .hint_text("搜索：名称 / uid / 备注"),
                );
                if search.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    app.query.clear();
                }
            });

        egui::ComboBox::from_id_salt("filter")
            .selected_text(match app.filter {
                None => "全部档位",
                Some(Variant::Cn) => "国内版",
                Some(Variant::Ai) => "国际版",
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut app.filter, None, "全部档位");
                ui.selectable_value(&mut app.filter, Some(Variant::Cn), "国内版");
                ui.selectable_value(&mut app.filter, Some(Variant::Ai), "国际版");
            });

        egui::ComboBox::from_id_salt("sort")
            .selected_text(app.sort.label())
            .show_ui(ui, |ui| {
                for mode in [
                    crate::app::SortMode::Recent,
                    crate::app::SortMode::Expiry,
                    crate::app::SortMode::Name,
                ] {
                    ui.selectable_value(&mut app.sort, mode, mode.label());
                }
            });
    });
}

fn empty_state(app: &mut App, ui: &mut egui::Ui, p: Palette) {
    ui.add_space(40.0);
    ui.vertical_centered(|ui| {
        ui.add(egui::Image::new(egui::load::SizedTexture::new(
            app.icon_tex.id(),
            egui::vec2(56.0, 56.0),
        )));
        ui.add_space(12.0);
        ui.label(
            RichText::new("账号库还是空的")
                .size(17.0)
                .strong()
                .color(p.text),
        );
        ui.add_space(4.0);
        ui.label(
            RichText::new(
                "先在 WorkBuddy 登录一个账号，再点「导入本机登录」；\n也可以「粘贴导入」官方认证文件或本程序导出的 JSON。",
            )
            .size(12.5)
            .color(p.muted),
        );
        ui.add_space(14.0);
        if ui::primary_button(ui, "导入本机登录（国内版）", true).clicked() {
            app.import_local(Variant::Cn);
        }
        ui.add_space(4.0);
        if ui::ghost_button(ui, "导入国际版").clicked() {
            app.import_local(Variant::Ai);
        }
    });
}

fn card(app: &App, ui: &mut egui::Ui, p: Palette, account: &Account, action: &mut Option<Action>) {
    let is_current = app.is_current(account);
    let (expiry, days) = expiry_text(account.expires_at);

    ui::card(p).show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal(|ui| {
            ui::avatar(ui, &account.title(), &account.id, 42.0);
            ui.add_space(6.0);
            // 先放右侧按钮，再把中间内容限制在按钮左侧的剩余宽度里，避免长 uid 把按钮挤出窗口。
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let busy = app.job.is_some();
                if ui::primary_button(ui, if is_current { "重新写入" } else { "切换" }, !busy)
                    .on_hover_text("写入该账号的登录态（可在弹窗里调整选项）")
                    .clicked()
                {
                    *action = Some(Action::Switch(account.id.clone()));
                }
                ui.menu_button("更多", |ui| {
                    ui.set_min_width(150.0);
                    if ui.button("备注…").clicked() {
                        *action = Some(Action::Note(account.id.clone()));
                        ui.close_menu();
                    }
                    ui.menu_button("显示字段", |ui| {
                        for field in [
                            DisplayField::Auto,
                            DisplayField::Note,
                            DisplayField::Nickname,
                            DisplayField::Phone,
                        ] {
                            if ui
                                .selectable_label(account.display_field == field, field.label())
                                .clicked()
                            {
                                *action = Some(Action::Display(account.id.clone(), field));
                                ui.close_menu();
                            }
                        }
                    });
                    if ui.button("复制 JSON（含凭据）").clicked() {
                        *action = Some(Action::CopyJson(account.id.clone()));
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button(RichText::new("删除").color(ui::DANGER)).clicked() {
                        *action = Some(Action::Delete(account.id.clone(), account.title()));
                        ui.close_menu();
                    }
                });
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.vertical(|ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new(account.title())
                                    .size(16.0)
                                    .strong()
                                    .color(p.text),
                            );
                            ui::variant_badge(ui, p, account.variant);
                            if is_current {
                                ui::pill(ui, "当前登录", ui::OK, ui::soft(ui::OK, p));
                            }
                            if account.token_is_encrypted() {
                                ui::pill(ui, "加密凭据", ui::WARN, ui::soft(ui::WARN, p))
                                    .on_hover_text(
                                        "该账号的 token 由客户端加密保存，只能原样写回，不能用于联网查询",
                                    );
                            }
                        });
                        ui.add_space(2.0);
                        ui.horizontal_wrapped(|ui| {
                            if let Some(uid) = &account.uid {
                                ui.label(
                                    RichText::new(format!("uid {uid}")).size(11.5).color(p.faint),
                                );
                            }
                            if let Some(domain) = &account.domain {
                                ui.label(
                                    RichText::new(format!("· {domain}")).size(11.5).color(p.faint),
                                );
                            }
                            if let Some(note) = &account.note {
                                ui.label(
                                    RichText::new(format!("· 备注 {note}"))
                                        .size(11.5)
                                        .color(p.muted),
                                );
                            }
                            if let Some(enterprise) = &account.enterprise_name {
                                ui.label(
                                    RichText::new(format!("· {enterprise}"))
                                        .size(11.5)
                                        .color(p.faint),
                                );
                            }
                        });
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            let color = ui::expiry_color(days, p);
                            ui::pill(ui, &format!("凭据 {expiry}"), color, ui::soft(color, p));
                            ui.label(
                                RichText::new(format!("到期 {}", fmt_ts_opt(account.expires_at)))
                                    .size(11.5)
                                    .color(p.faint),
                            );
                            if let Some(last) = account.last_switch_at {
                                ui.label(
                                    RichText::new(format!("· 上次切换 {}", fmt_ts_opt(Some(last))))
                                        .size(11.5)
                                        .color(p.faint),
                                );
                            }
                        });
                    });
                });
            });
        });
    });
}
