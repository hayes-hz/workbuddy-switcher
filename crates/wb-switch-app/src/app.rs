//! 应用状态与主循环。

use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::time::{Duration, Instant};

use eframe::egui;
use serde_json::Value;

use crate::ui;
use wb_switch_core::modules::account::Account;
use wb_switch_core::modules::auth_file;
use wb_switch_core::modules::config::{expiry_text, fmt_ts_opt, format_pos, format_size, now_ms};
use wb_switch_core::modules::process;
use wb_switch_core::modules::store::Store;
use wb_switch_core::modules::switch::{self, Options, Outcome};
use wb_switch_core::modules::update::{self, RemoteVersion};
use wb_switch_core::modules::variant::Variant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Accounts,
    Logs,
    Settings,
}

/// 界面主题：默认跟随系统，切换后写入 meta 持久化。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeMode {
    System,
    Light,
    Dark,
}

impl ThemeMode {
    pub const ALL: [ThemeMode; 3] = [ThemeMode::System, ThemeMode::Light, ThemeMode::Dark];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "light" => Self::Light,
            "dark" => Self::Dark,
            _ => Self::System,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::System => "跟随系统",
            Self::Light => "浅色",
            Self::Dark => "深色",
        }
    }

    pub fn preference(self) -> egui::ThemePreference {
        match self {
            Self::System => egui::ThemePreference::System,
            Self::Light => egui::ThemePreference::Light,
            Self::Dark => egui::ThemePreference::Dark,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortMode {
    Recent,
    Expiry,
    Name,
}

impl SortMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Recent => "最近切换",
            Self::Expiry => "到期时间",
            Self::Name => "名称",
        }
    }
}

/// 本机当前登录态快照。
#[derive(Clone, Debug, Default)]
pub struct CurrentSnapshot {
    pub present: bool,
    pub title: String,
    pub uid: Option<String>,
    pub expires_at: Option<i64>,
    /// 对应账号库里的哪条记录。
    pub matched: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Info,
    Ok,
    Err,
}

pub struct Status {
    pub text: String,
    pub level: Level,
}

impl Status {
    pub fn new(text: impl Into<String>, level: Level) -> Self {
        Self {
            text: text.into(),
            level,
        }
    }
}

/// 弹窗状态。渲染时整体取出（`mem::replace`），避免同时借用界面与状态。
pub enum Dialog {
    None,
    Switch {
        id: String,
        close: bool,
        launch: bool,
        backup: bool,
    },
    ImportJson {
        text: String,
        error: Option<String>,
    },
    Note {
        id: String,
        text: String,
    },
    Delete {
        id: String,
        title: String,
    },
    Export {
        json: String,
    },
    About,
}

/// 后台任务结果。
pub enum JobResult {
    Switch { outcome: Box<Outcome> },
    Failed { label: String, error: String },
    Update(Result<Option<RemoteVersion>, String>),
}

pub enum JobMsg {
    Progress(String),
    Done(Box<JobResult>),
}

pub struct Job {
    pub label: String,
    pub progress: String,
    rx: Receiver<JobMsg>,
}

pub struct UpdateState {
    pub latest: Option<RemoteVersion>,
    pub error: Option<String>,
    pub checked_at: Option<i64>,
}

pub struct App {
    pub store: Store,
    pub db_path: PathBuf,
    pub page: Page,
    pub accounts: Vec<Account>,
    pub current: Vec<(Variant, CurrentSnapshot)>,
    pub filter: Option<Variant>,
    pub query: String,
    pub sort: SortMode,
    pub status: Status,
    pub job: Option<Job>,
    pub dialog: Dialog,
    pub theme: ThemeMode,
    pub icon_tex: egui::TextureHandle,
    pub auto_close: bool,
    pub auto_launch: bool,
    pub backup: bool,
    pub update: UpdateState,
    pub logs: Vec<wb_switch_core::modules::store::SwitchLog>,
    /// 设置页「客户端路径」输入框（cn / ai），保存后写入 meta `exe.<variant>`。
    pub exe_inputs: [String; 2],
    legacy_checked: bool,
    /// 上一帧窗口是否有焦点；用于「切回窗口自动刷新」。
    focused_last: bool,
    last_auto_refresh: Option<Instant>,
    /// 上次写入 meta 的窗口几何（尺寸 + 位置）。
    last_geometry: Option<([f32; 2], [f32; 2])>,
    geometry_saved_at: Option<Instant>,
    window_title: String,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        ui::setup_fonts(&cc.egui_ctx);

        let db_path = wb_switch_core::modules::config::db_path();
        let mut status = Status::new("就绪", Level::Info);

        let store = match Store::open(&db_path) {
            Ok(store) => store,
            Err(error) => {
                // 数据库打不开时界面仍要起来，否则用户只能看到闪退。
                status = Status::new(error, Level::Err);
                Store::open(&std::env::temp_dir().join("wb-switcher-fallback.db"))
                    .expect("临时数据库不可用")
            }
        };

        let theme = store
            .meta("theme")
            .map(|raw| ThemeMode::parse(&raw))
            .unwrap_or(ThemeMode::System);
        cc.egui_ctx.set_theme(theme.preference());
        ui::apply_theme(&cc.egui_ctx);

        let icon_tex = cc.egui_ctx.load_texture(
            "app-icon",
            egui::ColorImage::from_rgba_unmultiplied(
                [ui::ICON_SIZE as usize, ui::ICON_SIZE as usize],
                ui::ICON_RGBA,
            ),
            egui::TextureOptions::LINEAR,
        );

        let exe_inputs = [
            exe_input_for(&store, Variant::Cn),
            exe_input_for(&store, Variant::Ai),
        ];

        let mut app = Self {
            store,
            db_path,
            page: Page::Accounts,
            accounts: Vec::new(),
            current: Vec::new(),
            filter: None,
            query: String::new(),
            sort: SortMode::Recent,
            status,
            job: None,
            dialog: Dialog::None,
            theme,
            icon_tex,
            auto_close: true,
            auto_launch: true,
            backup: true,
            update: UpdateState {
                latest: None,
                error: None,
                checked_at: None,
            },
            logs: Vec::new(),
            exe_inputs,
            legacy_checked: false,
            focused_last: false,
            last_auto_refresh: None,
            last_geometry: None,
            geometry_saved_at: None,
            window_title: String::new(),
        };

        app.auto_close = app.store.meta_bool("auto_close", true);
        app.auto_launch = app.store.meta_bool("auto_launch", true);
        app.backup = app.store.meta_bool("backup", true);
        app.update.checked_at = app
            .store
            .meta("update_checked_at")
            .and_then(|v| v.parse().ok());
        if let Some(tag) = app.store.meta("update_latest_tag") {
            app.update.latest = Some(RemoteVersion {
                url: app
                    .store
                    .meta("update_latest_url")
                    .unwrap_or_else(|| format!("https://github.com/{}/releases", update::REPO)),
                tag,
                published_at: String::new(),
                notes: String::new(),
                source: "cache",
            });
        }

        app.refresh();
        app
    }

    // ------------------------------------------------------------------
    // 主题、窗口与客户端路径
    // ------------------------------------------------------------------

    pub fn set_theme(&mut self, ctx: &egui::Context, mode: ThemeMode) {
        self.theme = mode;
        ctx.set_theme(mode.preference());
        ui::apply_theme(ctx);
        if let Err(error) = self.store.set_meta("theme", mode.as_str()) {
            self.status = Status::new(error, Level::Err);
        }
    }

    /// 凭据到期汇总：(已过期数量, 7 天内到期数量)。
    pub fn expiry_summary(&self) -> (usize, usize) {
        let mut expired = 0usize;
        let mut soon = 0usize;
        for account in &self.accounts {
            match expiry_text(account.expires_at).1 {
                Some(days) if days < 0 => expired += 1,
                Some(0..=7) => soon += 1,
                _ => {}
            }
        }
        (expired, soon)
    }

    /// 保存手动指定的客户端路径；空串表示恢复自动探测。
    pub fn save_exe_path(&mut self, variant: Variant, raw: &str) {
        let value = raw.trim();
        if !value.is_empty() && !std::path::Path::new(value).is_file() {
            self.status = Status::new(format!("路径不存在：{value}"), Level::Err);
            return;
        }
        let key = format!("exe.{}", variant.as_str());
        match self.store.set_meta(&key, value) {
            Ok(()) => {
                self.status = Status::new(
                    if value.is_empty() {
                        format!("已清空{}客户端路径，恢复自动探测", variant.label())
                    } else {
                        format!("已保存{}客户端路径", variant.label())
                    },
                    Level::Ok,
                );
            }
            Err(error) => self.status = Status::new(error, Level::Err),
        }
    }

    fn desired_title(&self) -> String {
        let active: Vec<String> = self
            .current
            .iter()
            .filter(|(_, snapshot)| snapshot.present)
            .map(|(variant, snapshot)| format!("{} {}", variant.label(), snapshot.title))
            .collect();
        if active.is_empty() {
            "wb-switcher".to_string()
        } else {
            format!("wb-switcher — {}", active.join(" / "))
        }
    }

    /// 焦点切回窗口时自动刷新；同时按需保存窗口尺寸与位置。
    fn handle_viewport(&mut self, ctx: &egui::Context) {
        let focused = ctx.input(|input| input.viewport().focused.unwrap_or(false));
        if focused && !self.focused_last && self.job.is_none() {
            let cooled = self
                .last_auto_refresh
                .is_none_or(|at| at.elapsed() >= Duration::from_millis(600));
            if cooled {
                self.last_auto_refresh = Some(Instant::now());
                self.refresh();
            }
        }
        self.focused_last = focused;
        self.save_window_geometry(ctx);
    }

    fn save_window_geometry(&mut self, ctx: &egui::Context) {
        let (inner, outer, minimized) = ctx.input(|input| {
            let viewport = input.viewport();
            (
                viewport.inner_rect,
                viewport.outer_rect,
                viewport.minimized.unwrap_or(false),
            )
        });
        if minimized {
            return;
        }
        let (Some(inner), Some(outer)) = (inner, outer) else {
            return;
        };
        let size = [inner.width(), inner.height()];
        let pos = [outer.min.x, outer.min.y];
        let size_ok =
            (480.0..=10_000.0).contains(&size[0]) && (360.0..=10_000.0).contains(&size[1]);
        let pos_ok =
            (-10_000.0..=20_000.0).contains(&pos[0]) && (-10_000.0..=20_000.0).contains(&pos[1]);
        if !size_ok || !pos_ok {
            return;
        }
        let changed = self.last_geometry.is_none_or(|(old_size, old_pos)| {
            (old_size[0] - size[0]).abs() > 2.0
                || (old_size[1] - size[1]).abs() > 2.0
                || (old_pos[0] - pos[0]).abs() > 2.0
                || (old_pos[1] - pos[1]).abs() > 2.0
        });
        if !changed {
            return;
        }
        let due = self
            .geometry_saved_at
            .is_none_or(|at| at.elapsed() >= Duration::from_millis(800));
        if !due {
            return;
        }
        self.last_geometry = Some((size, pos));
        self.geometry_saved_at = Some(Instant::now());
        let _ = self.store.set_meta("window.size", &format_size(size));
        let _ = self.store.set_meta("window.pos", &format_pos(pos));
    }

    // ------------------------------------------------------------------
    // 数据刷新
    // ------------------------------------------------------------------

    pub fn refresh(&mut self) {
        match self.store.accounts() {
            Ok(accounts) => self.accounts = accounts,
            Err(error) => self.status = Status::new(error, Level::Err),
        }
        self.reload_current();
        if let Ok(logs) = self.store.logs(200) {
            self.logs = logs;
        }
    }

    fn reload_current(&mut self) {
        self.current.clear();
        for variant in Variant::ALL {
            let root = auth_file::read_root(variant);
            let snapshot = match auth_file::import_current(variant) {
                Some(account) => {
                    let matched = root.as_ref().and_then(|root| {
                        self.accounts
                            .iter()
                            .find(|candidate| {
                                candidate.variant == variant && candidate.matches_auth_root(root)
                            })
                            .map(|candidate| candidate.id.clone())
                    });
                    CurrentSnapshot {
                        present: true,
                        title: account.title(),
                        uid: account.uid.clone(),
                        expires_at: account.expires_at,
                        matched,
                    }
                }
                None => CurrentSnapshot::default(),
            };
            self.current.push((variant, snapshot));
        }
    }

    pub fn current_of(&self, variant: Variant) -> &CurrentSnapshot {
        self.current
            .iter()
            .find(|(candidate, _)| *candidate == variant)
            .map(|(_, snapshot)| snapshot)
            .expect("快照按档位初始化")
    }

    pub fn is_current(&self, account: &Account) -> bool {
        self.current_of(account.variant).matched.as_deref() == Some(account.id.as_str())
    }

    /// 当前筛选与排序后的账号列表。
    pub fn visible_accounts(&self) -> Vec<&Account> {
        let query = self.query.trim().to_lowercase();
        let mut list: Vec<&Account> = self
            .accounts
            .iter()
            .filter(|account| self.filter.is_none_or(|variant| account.variant == variant))
            .filter(|account| {
                if query.is_empty() {
                    return true;
                }
                let haystack = [
                    account.title(),
                    account.note.clone().unwrap_or_default(),
                    account.uid.clone().unwrap_or_default(),
                    account.email.clone().unwrap_or_default(),
                    account.nickname.clone().unwrap_or_default(),
                ]
                .join(" ")
                .to_lowercase();
                haystack.contains(&query)
            })
            .collect();

        match self.sort {
            SortMode::Recent => list.sort_by_key(|account| -account.last_switch_at.unwrap_or(0)),
            SortMode::Expiry => list.sort_by_key(|account| account.expires_at.unwrap_or(i64::MAX)),
            SortMode::Name => list.sort_by_key(|left| left.title()),
        }
        list
    }

    // ------------------------------------------------------------------
    // 操作
    // ------------------------------------------------------------------

    pub fn import_local(&mut self, variant: Variant) {
        match auth_file::import_current(variant) {
            Some(account) => {
                let title = account.title();
                match self.store.upsert_collected(account) {
                    Ok(_) => {
                        self.status = Status::new(
                            format!("已从本机{}登录态导入：{title}", variant.label()),
                            Level::Ok,
                        );
                        self.refresh();
                    }
                    Err(error) => self.status = Status::new(error, Level::Err),
                }
            }
            None => {
                self.status = Status::new(
                    format!(
                        "未读到{}登录态（{}），请先在客户端登录一次",
                        variant.label(),
                        auth_file::auth_path(variant).display()
                    ),
                    Level::Err,
                )
            }
        }
    }

    pub fn import_json(&mut self, text: &str) -> Result<usize, String> {
        let value: Value =
            serde_json::from_str(text.trim()).map_err(|error| format!("JSON 解析失败：{error}"))?;
        let items: Vec<Value> = match &value {
            Value::Array(items) => items.clone(),
            Value::Object(map) => match map.get("accounts") {
                Some(Value::Array(items)) => items.clone(),
                _ => vec![value.clone()],
            },
            _ => return Err("需要 JSON 对象或数组".to_string()),
        };

        let mut imported = 0;
        for item in items {
            let account = if item.get("account").is_some() && item.get("auth").is_some() {
                // 官方认证文件结构
                auth_file::import_from_root(&item, Variant::Cn)
            } else {
                Account::from_export_json(&item)
            };
            if let Some(account) = account {
                self.store.upsert_collected(account)?;
                imported += 1;
            }
        }
        if imported == 0 {
            return Err("没有识别到可用账号（缺少 accessToken？）".to_string());
        }
        self.refresh();
        Ok(imported)
    }

    pub fn export_json(&self) -> String {
        let accounts: Vec<Value> = self
            .accounts
            .iter()
            .map(|account| account.to_export_json())
            .collect();
        serde_json::to_string_pretty(&Value::Array(accounts)).unwrap_or_else(|_| "[]".to_string())
    }

    pub fn start_switch(&mut self, account: &Account, options: Options) {
        let account = account.clone();
        let (tx, rx) = channel();
        let db_path = self.db_path.clone();
        let cached_exe = self
            .store
            .meta(&format!("exe.{}", account.variant.as_str()))
            .map(PathBuf::from);

        self.job = Some(Job {
            label: format!("切换到 {}", account.title()),
            progress: "准备中…".to_string(),
            rx,
        });

        std::thread::spawn(move || {
            let progress_tx = tx.clone();
            let progress = move |message: &str| {
                let _ = progress_tx.send(JobMsg::Progress(message.to_string()));
            };

            let result = (|| -> Result<Outcome, String> {
                let store = Store::open(&db_path)?;
                let outcome = switch::switch(&account, options, cached_exe, &progress)?;
                store.mark_switched(&account.id)?;
                store.log_switch(&account, true, "切换完成", outcome.backup.as_deref())?;
                if let Some(exe) = &outcome.exe {
                    let _ = store.set_meta(
                        &format!("exe.{}", account.variant.as_str()),
                        &exe.to_string_lossy(),
                    );
                }
                Ok(outcome)
            })();

            if let Err(error) = &result {
                if let Ok(store) = Store::open(&db_path) {
                    let _ = store.log_switch(&account, false, error, None);
                }
            }

            let payload = match result {
                Ok(outcome) => JobResult::Switch {
                    outcome: Box::new(outcome),
                },
                Err(error) => JobResult::Failed {
                    label: format!("切换到 {}", account.title()),
                    error,
                },
            };
            let _ = tx.send(JobMsg::Done(Box::new(payload)));
        });
    }

    pub fn check_update(&mut self) {
        if self.job.is_some() {
            return;
        }
        let (tx, rx) = channel();
        self.job = Some(Job {
            label: "检查更新".to_string(),
            progress: "正在访问 GitHub…".to_string(),
            rx,
        });
        std::thread::spawn(move || {
            let result = update::check_latest();
            let _ = tx.send(JobMsg::Done(Box::new(JobResult::Update(result))));
        });
    }

    pub fn persist_setting(&mut self, key: &str, value: bool) {
        if let Err(error) = self.store.set_meta_bool(key, value) {
            self.status = Status::new(error, Level::Err);
        }
    }

    fn poll_job(&mut self, ctx: &egui::Context) {
        let mut done: Option<Box<JobResult>> = None;
        let mut latest_progress: Option<String> = None;

        if let Some(job) = &self.job {
            loop {
                match job.rx.try_recv() {
                    Ok(JobMsg::Progress(message)) => latest_progress = Some(message),
                    Ok(JobMsg::Done(result)) => {
                        done = Some(result);
                        break;
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => break,
                }
            }
        }

        if let Some(message) = latest_progress {
            if let Some(job) = &mut self.job {
                job.progress = message;
            }
        }

        if let Some(result) = done {
            self.job = None;
            match *result {
                JobResult::Switch { outcome } => {
                    let mut text = format!("切换完成：{}", outcome.steps.join(" · "));
                    if !outcome.warnings.is_empty() {
                        text.push_str(&format!("（{}）", outcome.warnings.join("；")));
                    }
                    self.status = Status::new(text, Level::Ok);
                    self.refresh();
                }
                JobResult::Failed { label, error } => {
                    self.status = Status::new(format!("{label} 失败：{error}"), Level::Err);
                    self.refresh();
                }
                JobResult::Update(result) => match result {
                    Ok(latest) => {
                        self.update.error = None;
                        self.update.checked_at = Some(now_ms());
                        let _ = self
                            .store
                            .set_meta("update_checked_at", &now_ms().to_string());
                        match latest {
                            Some(remote) => {
                                let newer = update::is_newer(&remote.tag, update::CURRENT_VERSION);
                                let _ = self.store.set_meta("update_latest_tag", &remote.tag);
                                let _ = self.store.set_meta("update_latest_url", &remote.url);
                                self.status = Status::new(
                                    if newer {
                                        format!(
                                            "发现新版本 {}（当前 {}）",
                                            remote.tag,
                                            update::CURRENT_VERSION
                                        )
                                    } else {
                                        format!("已是最新版本 {}", update::CURRENT_VERSION)
                                    },
                                    Level::Ok,
                                );
                                self.update.latest = Some(remote);
                            }
                            None => {
                                self.status = Status::new(
                                    "仓库暂无 Release / Tag，视为已是最新",
                                    Level::Info,
                                );
                                self.update.latest = None;
                            }
                        }
                    }
                    Err(error) => {
                        self.update.error = Some(error.clone());
                        self.status = Status::new(format!("检查更新失败：{error}"), Level::Err);
                    }
                },
            }
        }

        if self.job.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(120));
        }
    }

    /// 首次启动时同步原项目 `accounts.json`：新增账号，并用更新的凭据刷新已有账号。
    fn migrate_legacy(&mut self) {
        if self.legacy_checked {
            return;
        }
        self.legacy_checked = true;
        match self.store.import_legacy_json() {
            Ok(sync) if sync.changed() => {
                self.status = Status::new(
                    format!(
                        "已同步旧版账号库：新增 {} 个，更新 {} 个凭据",
                        sync.imported, sync.updated
                    ),
                    Level::Ok,
                );
                self.refresh();
            }
            Ok(_) => {}
            Err(error) => {
                self.status = Status::new(format!("同步旧版账号库失败：{error}"), Level::Err)
            }
        }
    }

    pub fn last_checked_text(&self) -> String {
        fmt_ts_opt(self.update.checked_at)
    }
}

/// 设置页「客户端路径」输入框初值：优先已保存的 meta，其次自动探测结果。
fn exe_input_for(store: &Store, variant: Variant) -> String {
    if let Some(saved) = store.meta(&format!("exe.{}", variant.as_str())) {
        if !saved.trim().is_empty() {
            return saved;
        }
    }
    process::find_exe(variant)
        .map(|path| path.display().to_string())
        .unwrap_or_default()
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.migrate_legacy();
        self.poll_job(ctx);
        self.handle_viewport(ctx);

        let title = self.desired_title();
        if title != self.window_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.window_title = title;
        }

        let p = ui::palette(ctx);

        egui::TopBottomPanel::top("top")
            .frame(
                egui::Frame::new()
                    .fill(p.surface)
                    .inner_margin(egui::Margin::symmetric(18, 10))
                    .stroke(egui::Stroke::new(1.0_f32, p.border)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.add(egui::Image::new(egui::load::SizedTexture::new(
                        self.icon_tex.id(),
                        egui::vec2(28.0, 28.0),
                    )));
                    ui.add_space(2.0);
                    ui.label(
                        egui::RichText::new("wb-switcher")
                            .size(19.0)
                            .strong()
                            .color(p.text),
                    );
                    ui::pill(
                        ui,
                        &format!("v{}", update::CURRENT_VERSION),
                        p.muted,
                        p.control_bg,
                    );
                    ui.add_space(14.0);
                    if ui::nav_tab(ui, p, self.page == Page::Accounts, "账号").clicked() {
                        self.page = Page::Accounts;
                    }
                    if ui::nav_tab(ui, p, self.page == Page::Logs, "日志").clicked() {
                        self.page = Page::Logs;
                    }
                    if ui::nav_tab(ui, p, self.page == Page::Settings, "设置").clicked() {
                        self.page = Page::Settings;
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        egui::ComboBox::from_id_salt("theme-mode")
                            .selected_text(self.theme.label())
                            .width(104.0)
                            .show_ui(ui, |ui| {
                                for mode in ThemeMode::ALL {
                                    if ui
                                        .selectable_label(self.theme == mode, mode.label())
                                        .clicked()
                                    {
                                        self.set_theme(ctx, mode);
                                    }
                                }
                            });
                        let busy = self.job.is_some();
                        if ui
                            .add_enabled_ui(!busy, |ui| ui::ghost_button(ui, "刷新"))
                            .inner
                            .on_hover_text("重新读取账号库与本机登录态（切回本窗口时也会自动刷新）")
                            .clicked()
                        {
                            self.refresh();
                            self.status = Status::new("已刷新", Level::Info);
                        }
                    });
                });
            });

        egui::TopBottomPanel::bottom("status")
            .frame(
                egui::Frame::new()
                    .fill(p.surface)
                    .inner_margin(egui::Margin::symmetric(18, 7))
                    .stroke(egui::Stroke::new(1.0_f32, p.border)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if let Some(job) = &self.job {
                        ui.spinner();
                        ui.label(
                            egui::RichText::new(format!("{}：{}", job.label, job.progress))
                                .size(12.0)
                                .color(ui::ACCENT),
                        );
                    } else {
                        let color = match self.status.level {
                            Level::Info => p.muted,
                            Level::Ok => ui::readable(ui::OK, p),
                            Level::Err => ui::readable(ui::DANGER, p),
                        };
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                        ui.painter().circle_filled(rect.center(), 3.5, color);
                        ui.label(
                            egui::RichText::new(&self.status.text)
                                .size(12.0)
                                .color(color),
                        );
                    }
                });
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(p.bg)
                    .inner_margin(egui::Margin::symmetric(18, 14)),
            )
            .show(ctx, |ui| match self.page {
                Page::Accounts => ui::accounts::page(self, ui),
                Page::Logs => ui::logs::page(self, ui),
                Page::Settings => ui::settings::page(self, ui),
            });

        self.dialogs(ctx);
    }
}

impl App {
    fn dialogs(&mut self, ctx: &egui::Context) {
        let dialog = std::mem::replace(&mut self.dialog, Dialog::None);
        let p = ui::palette(ctx);
        match dialog {
            Dialog::None => {}
            Dialog::Switch {
                id,
                mut close,
                mut launch,
                mut backup,
            } => {
                let Some(account) = self.accounts.iter().find(|item| item.id == id).cloned() else {
                    return;
                };
                let mut open = true;
                let mut start = false;
                let mut canceled = false;
                let mut escape = false;
                let busy = self.job.is_some();
                egui::Window::new("切换账号")
                    .collapsible(false)
                    .resizable(false)
                    .open(&mut open)
                    .show(ctx, |ui| {
                        ui.set_min_width(380.0);
                        ui.horizontal(|ui| {
                            ui::avatar(ui, &account.title(), &account.id, 36.0);
                            ui.add_space(4.0);
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        egui::RichText::new(account.title())
                                            .size(15.5)
                                            .strong()
                                            .color(p.text),
                                    );
                                    ui::variant_badge(ui, p, account.variant);
                                });
                                ui.label(
                                    egui::RichText::new(account.subtitle())
                                        .size(11.5)
                                        .color(p.faint),
                                );
                            });
                        });
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui::expiry_chip(ui, account.expires_at);
                            ui.label(
                                egui::RichText::new(format!(
                                    "到期 {}",
                                    fmt_ts_opt(account.expires_at)
                                ))
                                .size(11.5)
                                .color(p.faint),
                            );
                        });
                        match expiry_text(account.expires_at).1 {
                            Some(days) if days < 0 => {
                                ui.add_space(6.0);
                                egui::Frame::new()
                                    .fill(ui::soft(ui::DANGER, p))
                                    .corner_radius(10.0)
                                    .inner_margin(egui::Margin::symmetric(12, 8))
                                    .show(ui, |ui| {
                                        ui.label(
                                            egui::RichText::new(
                                                "该账号凭据已过期，切换后可能需要在客户端重新登录。",
                                            )
                                            .size(12.0)
                                            .color(ui::DANGER),
                                        );
                                    });
                            }
                            Some(0..=7) => {
                                ui.add_space(6.0);
                                egui::Frame::new()
                                    .fill(ui::soft(ui::WARN, p))
                                    .corner_radius(10.0)
                                    .inner_margin(egui::Margin::symmetric(12, 8))
                                    .show(ui, |ui| {
                                        ui.label(
                                            egui::RichText::new(
                                                "该账号凭据 7 天内到期，建议先在客户端刷新登录。",
                                            )
                                            .size(12.0)
                                            .color(ui::WARN),
                                        );
                                    });
                            }
                            _ => {}
                        }
                        ui.add_space(8.0);
                        ui.separator();
                        ui.add_space(4.0);
                        ui.checkbox(
                            &mut close,
                            egui::RichText::new("写入前关闭客户端（推荐）").size(13.0),
                        );
                        ui.checkbox(
                            &mut backup,
                            egui::RichText::new("覆盖前备份当前认证文件").size(13.0),
                        );
                        ui.checkbox(
                            &mut launch,
                            egui::RichText::new("写入后重新启动客户端").size(13.0),
                        );
                        ui.add_space(10.0);
                        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                            escape = true;
                        }
                        if ui.input(|i| i.key_pressed(egui::Key::Enter)) && !busy {
                            start = true;
                        }
                        ui.horizontal(|ui| {
                            if ui::ghost_button(ui, "取消（Esc）").clicked() {
                                start = false;
                                canceled = true;
                            }
                            if ui::primary_button(ui, "开始切换（Enter）", !busy).clicked() {
                                start = true;
                            }
                        });
                    });
                if escape {
                    canceled = true;
                    open = false;
                }

                if start {
                    self.auto_close = close;
                    self.auto_launch = launch;
                    self.backup = backup;
                    self.persist_setting("auto_close", close);
                    self.persist_setting("auto_launch", launch);
                    self.persist_setting("backup", backup);
                    self.start_switch(
                        &account,
                        Options {
                            close_before: close,
                            launch_after: launch,
                            backup,
                        },
                    );
                } else if open && !canceled {
                    self.dialog = Dialog::Switch {
                        id,
                        close,
                        launch,
                        backup,
                    };
                }
            }
            Dialog::ImportJson { text, error } => {
                let mut open = true;
                let mut buffer = text;
                let mut action: Option<bool> = None;
                egui::Window::new("导入账号 JSON")
                    .collapsible(false)
                    .resizable(true)
                    .default_width(560.0)
                    .open(&mut open)
                    .show(ctx, |ui| {
                        ui.label(
                            egui::RichText::new(
                                "支持本程序导出的数组、官方认证文件（含 account / auth 段）、单个账号对象。",
                            )
                            .size(12.0)
                            .color(p.muted),
                        );
                        ui.add_space(4.0);
                        egui::Frame::new()
                            .fill(p.surface_alt)
                            .stroke(egui::Stroke::new(1.0_f32, p.border))
                            .corner_radius(10.0)
                            .inner_margin(egui::Margin::same(10))
                            .show(ui, |ui| {
                                egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                                    ui.add(
                                        egui::TextEdit::multiline(&mut buffer)
                                            .frame(false)
                                            .desired_rows(12)
                                            .desired_width(f32::INFINITY)
                                            .hint_text("在此粘贴 JSON"),
                                    );
                                });
                            });
                        if let Some(message) = &error {
                            ui.colored_label(ui::DANGER, message);
                        }
                        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                            action = Some(false);
                        }
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            if ui::ghost_button(ui, "取消（Esc）").clicked() {
                                action = Some(false);
                            }
                            if ui::primary_button(ui, "导入", true).clicked() {
                                action = Some(true);
                            }
                        });
                    });

                match action {
                    Some(true) => match self.import_json(&buffer) {
                        Ok(count) => {
                            self.status = Status::new(format!("已导入 {count} 个账号"), Level::Ok);
                        }
                        Err(message) => {
                            self.dialog = Dialog::ImportJson {
                                text: buffer,
                                error: Some(message),
                            };
                        }
                    },
                    Some(false) => {}
                    None if open => {
                        self.dialog = Dialog::ImportJson {
                            text: buffer,
                            error,
                        };
                    }
                    None => {}
                }
            }
            Dialog::Note { id, text } => {
                let mut open = true;
                let mut buffer = text;
                let mut save = false;
                let mut canceled = false;
                let mut escape = false;
                egui::Window::new("备注")
                    .collapsible(false)
                    .resizable(false)
                    .open(&mut open)
                    .show(ctx, |ui| {
                        ui.set_min_width(360.0);
                        ui.label(
                            egui::RichText::new("备注只保存在本机，用于区分账号。")
                                .size(12.0)
                                .color(p.muted),
                        );
                        ui.add_space(4.0);
                        let edit = egui::Frame::new()
                            .fill(p.surface_alt)
                            .stroke(egui::Stroke::new(1.0_f32, p.border))
                            .corner_radius(9.0)
                            .inner_margin(egui::Margin::symmetric(10, 6))
                            .show(ui, |ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut buffer)
                                        .frame(false)
                                        .desired_width(320.0)
                                        .hint_text("例如：工作号 / 测试号"),
                                )
                            })
                            .inner;
                        if edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            save = true;
                        }
                        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                            escape = true;
                        }
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            if ui::ghost_button(ui, "取消（Esc）").clicked() {
                                canceled = true;
                            }
                            if ui::primary_button(ui, "保存（Enter）", true).clicked() {
                                save = true;
                            }
                        });
                    });
                if escape {
                    canceled = true;
                    open = false;
                }

                if save {
                    match self.store.set_note(&id, &buffer) {
                        Ok(()) => {
                            self.status = Status::new("备注已保存", Level::Ok);
                            self.refresh();
                        }
                        Err(message) => self.status = Status::new(message, Level::Err),
                    }
                } else if open && !canceled {
                    self.dialog = Dialog::Note { id, text: buffer };
                }
            }
            Dialog::Delete { id, title } => {
                let mut open = true;
                let mut confirm = false;
                let mut canceled = false;
                egui::Window::new("删除账号")
                    .collapsible(false)
                    .resizable(false)
                    .open(&mut open)
                    .show(ctx, |ui| {
                        ui.set_min_width(340.0);
                        ui.label(
                            egui::RichText::new(format!("确定从账号库删除「{title}」？"))
                                .size(14.0)
                                .strong()
                                .color(p.text),
                        );
                        ui.label(
                            egui::RichText::new("只删除本机记录，不影响已登录的客户端。")
                                .size(12.0)
                                .color(p.muted),
                        );
                        ui.add_space(10.0);
                        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                            canceled = true;
                        }
                        ui.horizontal(|ui| {
                            if ui::ghost_button(ui, "取消（Esc）").clicked() {
                                canceled = true;
                            }
                            let danger = ui.scope(|ui| {
                                let v = ui.visuals_mut();
                                v.widgets.inactive.weak_bg_fill = ui::DANGER;
                                v.widgets.inactive.bg_stroke = egui::Stroke::NONE;
                                v.widgets.hovered.weak_bg_fill =
                                    egui::Color32::from_rgb(0xB9, 0x1C, 0x1C);
                                v.widgets.hovered.bg_stroke = egui::Stroke::NONE;
                                v.widgets.active.weak_bg_fill =
                                    egui::Color32::from_rgb(0x99, 0x1B, 0x1B);
                                v.widgets.active.bg_stroke = egui::Stroke::NONE;
                                ui.add(
                                    egui::Button::new(
                                        egui::RichText::new("删除")
                                            .size(13.5)
                                            .strong()
                                            .color(egui::Color32::WHITE),
                                    )
                                    .min_size(egui::vec2(76.0, 32.0)),
                                )
                            });
                            if danger.inner.clicked() {
                                confirm = true;
                            }
                        });
                    });

                if confirm {
                    match self.store.delete(&id) {
                        Ok(()) => {
                            self.status = Status::new("已删除账号", Level::Ok);
                            self.refresh();
                        }
                        Err(message) => self.status = Status::new(message, Level::Err),
                    }
                } else if open && !canceled {
                    self.dialog = Dialog::Delete { id, title };
                }
            }
            Dialog::Export { json } => {
                let mut open = true;
                egui::Window::new("导出账号")
                    .collapsible(false)
                    .resizable(true)
                    .default_width(560.0)
                    .open(&mut open)
                    .show(ctx, |ui| {
                        egui::Frame::new()
                            .fill(ui::soft(ui::WARN, p))
                            .corner_radius(10.0)
                            .inner_margin(egui::Margin::symmetric(12, 8))
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new("下面内容含登录凭据，请勿分享给他人。")
                                        .size(12.0)
                                        .strong()
                                        .color(ui::WARN),
                                );
                            });
                        ui.add_space(6.0);
                        egui::Frame::new()
                            .fill(p.surface_alt)
                            .stroke(egui::Stroke::new(1.0_f32, p.border))
                            .corner_radius(10.0)
                            .inner_margin(egui::Margin::same(10))
                            .show(ui, |ui| {
                                egui::ScrollArea::vertical()
                                    .max_height(300.0)
                                    .show(ui, |ui| {
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(&json)
                                                    .monospace()
                                                    .size(11.5)
                                                    .color(p.muted),
                                            )
                                            .selectable(true),
                                        );
                                    });
                            });
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if ui::primary_button(ui, "复制到剪贴板", true).clicked() {
                                ui.ctx().copy_text(json.clone());
                            }
                        });
                    });
                if open {
                    self.dialog = Dialog::Export { json };
                }
            }
            Dialog::About => {
                let mut open = true;
                egui::Window::new("关于")
                    .collapsible(false)
                    .resizable(false)
                    .open(&mut open)
                    .show(ctx, |ui| {
                        ui.set_min_width(400.0);
                        ui.horizontal(|ui| {
                            ui.add(egui::Image::new(egui::load::SizedTexture::new(
                                self.icon_tex.id(),
                                egui::vec2(36.0, 36.0),
                            )));
                            ui.vertical(|ui| {
                                ui.label(
                                    egui::RichText::new("wb-switcher")
                                        .size(16.0)
                                        .strong()
                                        .color(p.text),
                                );
                                ui.label(
                                    egui::RichText::new(format!(
                                        "v{} · MIT License",
                                        update::CURRENT_VERSION
                                    ))
                                    .size(11.5)
                                    .color(p.faint),
                                );
                            });
                        });
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new(
                                "独立重写的 WorkBuddy / CodeBuddy 账号切换工具。\n\
                                 与原项目 changexbc/workbuddy-switch 无关联；非官方产品。",
                            )
                            .size(12.0)
                            .color(p.muted),
                        );
                        ui.add_space(6.0);
                        ui.separator();
                        ui.add_space(4.0);
                        ui::kv(ui, "数据库", &self.db_path.display().to_string());
                        ui::kv(
                            ui,
                            "备份目录",
                            &wb_switch_core::modules::config::backup_dir()
                                .display()
                                .to_string(),
                        );
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if ui::ghost_button(ui, "打开数据目录").clicked() {
                                let _ = wb_switch_core::modules::process::reveal_dir(
                                    &wb_switch_core::modules::config::store_dir(),
                                );
                            }
                            if ui::ghost_button(ui, "项目主页").clicked() {
                                let _ = wb_switch_core::modules::process::open_url(&format!(
                                    "https://github.com/{}",
                                    update::REPO
                                ));
                            }
                        });
                    });
                if open {
                    self.dialog = Dialog::About;
                }
            }
        }
    }
}
