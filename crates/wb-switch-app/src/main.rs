//! wb-switcher：Rust + egui + SQLite 的 WorkBuddy / CodeBuddy 账号切换工具。
//!
//! 启动参数：
//!   （无）            打开图形界面
//!   --status         终端输出本机当前登录账号
//!   --list           终端列出账号库（标注当前登录与到期剩余）
//!   --switch <账户>  终端直接切换（id / uid / 备注 / 昵称 / 邮箱 / 手机号，支持模糊匹配）
//!   --version        版本号

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod ui;

use std::process::ExitCode;
use std::sync::Arc;

use wb_switch_core::modules::account::tokens_match;
use wb_switch_core::modules::auth_file;
use wb_switch_core::modules::config::{expiry_text, fmt_ts_opt, parse_pos, parse_size};
use wb_switch_core::modules::lookup;
use wb_switch_core::modules::store::Store;
use wb_switch_core::modules::switch::{self, Options};
use wb_switch_core::modules::update::CURRENT_VERSION;
use wb_switch_core::modules::variant::Variant;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(command) = args.first() {
        match command.as_str() {
            "--status" | "status" => {
                attach_console();
                return match print_status() {
                    Ok(()) => ExitCode::SUCCESS,
                    Err(error) => fail(&error),
                };
            }
            "--list" | "list" => {
                attach_console();
                return match print_list() {
                    Ok(()) => ExitCode::SUCCESS,
                    Err(error) => fail(&error),
                };
            }
            "--switch" | "switch" => {
                attach_console();
                let Some(target) = args.get(1) else {
                    return fail("用法：--switch <id / uid / 备注 / 昵称 / 邮箱 / 手机号>");
                };
                return match run_switch(target) {
                    Ok(()) => ExitCode::SUCCESS,
                    Err(error) => fail(&error),
                };
            }
            "--version" | "-V" => {
                attach_console();
                println!("wb-switcher {CURRENT_VERSION}");
                return ExitCode::SUCCESS;
            }
            "--help" | "-h" => {
                attach_console();
                print_help();
                return ExitCode::SUCCESS;
            }
            _ => {}
        }
    }

    run_gui()
}

fn run_gui() -> ExitCode {
    let (size, pos) = load_window_geometry();
    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_inner_size(size.unwrap_or([980.0, 680.0]))
        .with_min_inner_size([720.0, 480.0])
        .with_title("wb-switcher")
        .with_icon(Arc::new(icon_data()));
    if let Some(pos) = pos {
        viewport = viewport.with_position(pos);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    match eframe::run_native(
        "wb-switcher",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    ) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => fail(&format!("界面启动失败：{error}")),
    }
}

/// 窗口图标：原创图标（128x128 RGBA 原始像素，与 `assets/icon.png` 同源）。
fn icon_data() -> eframe::egui::IconData {
    eframe::egui::IconData {
        rgba: ui::ICON_RGBA.to_vec(),
        width: ui::ICON_SIZE,
        height: ui::ICON_SIZE,
    }
}

/// 读取上次保存的窗口尺寸与位置；没有记录或数据库打不开时返回 (None, None)。
fn load_window_geometry() -> (Option<[f32; 2]>, Option<[f32; 2]>) {
    let Ok(store) = Store::open_default() else {
        return (None, None);
    };
    let size = store.meta("window.size").and_then(|raw| parse_size(&raw));
    let pos = store.meta("window.pos").and_then(|raw| parse_pos(&raw));
    (size, pos)
}

fn fail(message: &str) -> ExitCode {
    eprintln!("{message}");
    ExitCode::FAILURE
}

fn print_help() {
    println!(
        "wb-switcher {CURRENT_VERSION}\n\
         \n\
         不带参数启动图形界面。\n\
         --status         显示本机当前登录账号\n\
         --list           列出账号库（标注当前登录与到期剩余）\n\
         --switch <账户>  直接切换：支持 id、uid、备注、昵称、邮箱、手机号（模糊匹配）\n\
         --version        版本号"
    );
}

fn print_status() -> Result<(), String> {
    let store = Store::open_default()?;
    let accounts = store.accounts()?;
    let mut known = false;

    for variant in Variant::ALL {
        match auth_file::import_current(variant) {
            Some(current) => {
                known = true;
                println!("{}：{}", variant.label(), current.title());
                if let Some(uid) = &current.uid {
                    println!("  uid      {uid}");
                }
                if let Some(domain) = &current.domain {
                    println!("  域名     {domain}");
                }
                println!(
                    "  到期     {}（{}）",
                    fmt_ts_opt(current.expires_at),
                    expiry_text(current.expires_at).0
                );
                let matched = accounts.iter().any(|account| {
                    account.variant == variant
                        && tokens_match(&account.access_token, &current.access_token)
                });
                if !matched {
                    println!("  （该登录态尚未加入账号库）");
                }
            }
            None => println!("{}：未登录", variant.label()),
        }
    }

    if !known {
        return Err("未检测到任何 WorkBuddy 登录态".to_string());
    }
    Ok(())
}

fn print_list() -> Result<(), String> {
    let store = Store::open_default()?;
    let accounts = store.accounts()?;
    if accounts.is_empty() {
        println!("账号库为空");
        return Ok(());
    }
    let current_tokens: Vec<serde_json::Value> = Variant::ALL
        .iter()
        .filter_map(|variant| auth_file::import_current(*variant))
        .map(|account| account.access_token)
        .collect();
    for account in accounts {
        let is_current = current_tokens
            .iter()
            .any(|token| tokens_match(token, &account.access_token));
        println!(
            "{}  {:<6}  {:<28}  uid={}  到期={}（{}）{}",
            account.id,
            account.variant.label(),
            account.title(),
            account.uid.as_deref().unwrap_or("-"),
            fmt_ts_opt(account.expires_at),
            expiry_text(account.expires_at).0,
            if is_current { "  ← 当前" } else { "" }
        );
    }
    Ok(())
}

fn run_switch(target: &str) -> Result<(), String> {
    let store = Store::open_default()?;
    let accounts = store.accounts()?;
    let account = lookup::resolve_account(&accounts, target).map_err(|error| error.message())?;

    let exe = store
        .meta(&format!("exe.{}", account.variant.as_str()))
        .map(std::path::PathBuf::from);

    let progress = |message: &str| println!("[切换] {message}");
    let outcome = switch::switch(&account, Options::default(), exe, &progress)?;
    store.mark_switched(&account.id)?;
    store.log_switch(&account, true, "命令行切换完成", outcome.backup.as_deref())?;
    if let Some(path) = &outcome.exe {
        let _ = store.set_meta(
            &format!("exe.{}", account.variant.as_str()),
            &path.to_string_lossy(),
        );
    }
    println!("已切换到 {}", account.title());
    Ok(())
}

/// Windows 下本程序是 GUI 子系统，命令行模式需要挂到父进程控制台才能看到输出。
#[cfg(target_os = "windows")]
fn attach_console() {
    #[link(name = "kernel32")]
    extern "system" {
        fn AttachConsole(process_id: u32) -> i32;
    }
    const ATTACH_PARENT_PROCESS: u32 = 0xFFFF_FFFF;
    unsafe {
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

#[cfg(not(target_os = "windows"))]
fn attach_console() {}
