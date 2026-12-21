<p align="center">
  <img src="crates/wb-switch-app/assets/icon.png" width="96" height="96" alt="wb-switcher 图标">
</p>

<h1 align="center">wb-switcher</h1>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-green.svg" alt="License: MIT"></a>
  <a href="https://github.com/hayes-hz/workbuddy-switcher/releases"><img src="https://img.shields.io/github/v/release/hayes-hz/workbuddy-switcher" alt="Release"></a>
  <a href="#构建"><img src="https://img.shields.io/badge/Rust-1.85%2B-orange.svg" alt="Rust"></a>
  <img src="https://img.shields.io/badge/platform-Windows-blue.svg" alt="Platform">
</p>

**WorkBuddy / CodeBuddy 多账号切换器：Rust + egui + SQLite 原生重写，单个 exe、没有 WebView，在本机多个账号之间一键切换登录态。**

- **一键切换**：备份 → 关闭客户端 → 写认证文件 → 重启客户端，带进度与逐步结果
- **账号库**：SQLite 本地存储，支持导入本机登录、粘贴导入、导出、备注、删除
- **双档位**：国内版与国际版各自独立的登录态文件与账号分区
- **现代界面**：浅色 / 深色 / 跟随系统三态主题，圆角卡片、药丸徽标、账号头像、分段导航
- **顺手交互**：窗口大小与位置自动记住；切回窗口自动刷新；弹窗 Enter 确认 / Esc 取消；危险操作收进「更多」菜单
- **命令行**：`--status` / `--list` / `--switch <账户>`，支持按备注、昵称、邮箱、手机号模糊匹配
- **客户端路径自动探测**：先读旧版共享 `workbuddy_exe.json`（例如装在 `D:\Software\WorkBuddy`），再常见安装目录与注册表；设置页可手动覆盖
- **旧版账号库同步**：启动时把原项目 `accounts.json` 里更新的凭据同步进来，保留本地备注、显示偏好与切换记录
- **原创图标**：蓝紫渐变 + 白色双向切换箭头，嵌入 exe 资源、窗口图标与顶栏

## 快速开始

[![License: MITNC-1.0](https://img.shields.io/badge/License-MITNC--1.0-red.svg)](https://github.com/the-shop/mitnc/blob/main/LICENSE)

1. 从 [Releases](https://github.com/hayes-hz/workbuddy-switcher/releases) 下载，或源码构建：`cargo build --release`，产物为 `target/release/wb-switcher.exe`
2. 先在 WorkBuddy 客户端登录一个账号，打开 wb-switcher 点「导入本机登录」
3. 换另一个账号登录客户端后再次导入，点目标账号的「切换」即可

> 非官方项目，与腾讯及原项目作者无关。账号 token 在本地明文存储，不要分享导出的凭据。完整说明见下文。

## 二开优化（0.3.0）

基于 `hayes-hz/workbuddy-switcher` 0.2.1（`UPSTREAM_REF = 482a0d5`），按日常使用习惯做的改造，全部改动都在本仓库内，不改变认证文件格式与数据库 schema：

| 优化 | 说明 | 侵入等级 |
|---|---|---|
| 原创图标 | `scripts/make_icon.py` 生成 1024 PNG、多尺寸 ICO 与 128px RGBA；`build.rs` 嵌入 exe 资源，窗口图标与顶栏共用同一份像素 | 资源 + 构建脚本（低） |
| 现代化界面 | 重写 `ui/mod.rs` 与三个页面、顶栏、底栏、弹窗：浅色/深色两套配色、圆角卡片、药丸徽标、账号头像、分段导航、状态圆点 | 仅宿主层（低） |
| 主题三态 | 跟随系统 / 浅色 / 深色，默认跟随系统；写入 meta `theme` 持久化 | 仅宿主层（低） |
| 窗口记忆 | 记住窗口尺寸与位置（meta `window.size` / `window.pos`），下次启动恢复；最小化时不写库 | 宿主层 + core 解析函数（低） |
| 焦点自动刷新 | 从客户端切回本窗口时自动重读登录态与账号库（600ms 冷却），不必手点「刷新」 | 仅宿主层（低） |
| 键盘确认 | 切换 / 备注弹窗 Enter 确认、Esc 取消；删除弹窗只设 Esc 取消，不设 Enter 防误删 | 仅宿主层（低） |
| 卡片操作收纳 | 备注 / 显示字段 / 复制 JSON / 删除收进「更多」菜单，主行只留「切换」主按钮 | 仅宿主层（低） |
| 到期提醒 | 顶部汇总已过期 / 7 天内到期账号；切换弹窗对过期凭据给红色风险提示 | 仅宿主层（低） |
| 命令行模糊匹配 | `--switch` 支持 id、uid、备注、昵称、邮箱、手机号；命中多个时报错列出候选，不擅自切换；`--list` 标「← 当前」与剩余天数 | core 新增 `lookup` 模块（低） |
| 客户端路径探测 | `find_exe` 优先读旧版 `workbuddy_exe.json`（字段 `cn` / `ai`），再常见目录与注册表；设置页可手动填写或「探测」 | core `process` 模块（低） |
| 旧版凭据同步 | 启动时同步 `accounts.json`：新增账号，并用到期时间更晚的凭据刷新已有账号；保留本地 id、备注、显示偏好、切换记录 | core `store` 模块（中） |
| 窗口标题 | 显示当前登录账号：`wb-switcher — 国内版 xxx / 国际版 yyy` | 仅宿主层（低） |
| 写后校验可见 | 切换步骤文案明确「写后校验通过」 | core `switch` 模块（低） |

**回滚**：数据层只新增 meta 键（`theme` / `window.size` / `window.pos`），旧版本忽略未知键；功能回滚直接 `git revert` 对应提交。图标资源在 `crates/wb-switch-app/assets/`，删除 `build.rs` 的 `embed-resource` 依赖即可回到无资源嵌入的构建。

## 当前实现范围

| 能力 | 状态 | 说明 |
|---|:---:|---|
| 账号库 | ✅ | SQLite；导入本机登录态、粘贴导入、导出、备注、显示字段、删除 |
| 账号切换 | ✅ | 备份 → 关闭客户端 → 写认证 → 启动，带进度、逐步结果与写后校验 |
| 国内版 / 国际版 | ✅ | 两个档位各自独立的登录态文件与账号分区 |
| 当前登录识别 | ✅ | 按 token 值比对，卡片上标「当前登录」 |
| 切换日志 | ✅ | 成功 / 失败、目标账号、备份路径，可清空 |
| 旧数据迁移 | ✅ | 启动时同步原项目 `accounts.json`（幂等，不删原文件），更新已有账号凭据 |
| 版本检查 | ✅ | 读 GitHub Releases / Tags，只提示不自动替换 |
| 命令行 | ✅ | `--status` / `--list` / `--switch`（模糊匹配） |
| 界面主题 / 窗口记忆 / 焦点刷新 | ✅ | 0.3.0 新增，见「二开优化」 |
| 客户端路径探测 | ✅ | 旧版 `workbuddy_exe.json` → 常见目录 → 注册表；设置页可覆盖 |
| 原创图标 | ✅ | 1024 PNG + 多尺寸 ICO，嵌入 exe / 窗口 / 顶栏 |
| 会话复制 / 关联会话 | ❌ | 原项目核心卖点之一，依赖各客户端私有会话库，未移植 |
| 积分、Token 统计 | ❌ | 依赖官方计费接口与响应结构，未移植 |
| OAuth 扫码登录 | ❌ | 需要完整设备码流程与回调处理，未移植 |
| CodeBuddy CLI / IDE / VS Code / JetBrains 切换 | ❌ | 每端一套配置布局与注入逻辑，未移植 |
| 自动轮换、悬浮窗、托盘 | ❌ | 未实现 |

没做的部分不做「看起来支持」：界面上没有入口，比给一个点了报错的按钮更诚实。

## 目录结构

与原项目同构：cargo workspace + `crates/wb-switch-core` 业务内核 + 一个宿主 crate。差异只在宿主——原项目是 `src-tauri`（Tauri + React），本项目是 `crates/wb-switch-app`（egui）。

```
.
├── Cargo.toml                    # workspace + 公共依赖/版本
├── CHANGELOG.md                  # 版本记录
├── scripts/
│   └── make_icon.py              # 原创图标生成脚本（PNG / ICO / RGBA）
├── crates/
│   ├── wb-switch-core/           # 业务内核，不依赖任何 GUI
│   │   └── src/modules/
│   │       ├── account.rs        # 账号模型与展示字段
│   │       ├── auth_file.rs      # 认证文件读取、合并写入、导入导出
│   │       ├── config.rs         # 数据目录、时间、窗口几何解析与原子写
│   │       ├── lookup.rs         # 账号模糊匹配（0.3.0 新增）
│   │       ├── process.rs        # 进程关闭/探测、客户端路径定位、打开目录/链接
│   │       ├── store.rs          # SQLite 账号库、日志与旧版 accounts.json 同步
│   │       ├── switch.rs         # 切换编排
│   │       ├── update.rs         # 版本检查
│   │       └── variant.rs        # 国内版/国际版档位
│   └── wb-switch-app/            # 宿主层（egui）
│       ├── build.rs              # 嵌入 exe 图标资源
│       ├── assets/               # icon.png / icon.ico / icon-128.rgba / app.rc
│       └── src/
│           ├── main.rs           # 入口 + 命令行 + 窗口几何/图标
│           ├── app.rs            # 状态机、主题、窗口记忆、后台任务
│           └── ui/               # 公共组件 / accounts / logs / settings
└── .github/workflows/ci.yml
```

模块文件名与原项目 `crates/wb-switch-core/src/modules/` 一一对应，读原项目的人不需要换脑子。没有 `src-tauri`、`src/`（React）、`crates/wb-switch-server`、`vendor/`：WebView 前端与 WebUI 服务端在本项目里不存在，摆空壳目录只会误导。

## 设计要点

这些是原项目踩过的坑，重写时按同样的口径处理：

1. **合并而不是覆盖认证文件**。`workbuddy-desktop.info` 里有 `account / auth / accounts / allAccounts` 四段，`allAccounts` 是客户端本地的账号列表。整文件覆盖成「只有目标账号」会让官方客户端里的账号历史消失，所以写入时先读旧文件、按 uid 去重并入目标账号再回写。
2. **写之前必须让客户端退出**。它退出时会用内存里的旧登录态覆盖文件，导致「切了但没生效」。所以先 `taskkill` 并对同名进程做精确匹配（`WorkBuddy` 不会误伤 `WorkBuddyAI`），等进程真的消失再写。
3. **加密 token 原样回写**。WorkBuddy 5.6 起 `accessToken` 可能是 `{"$wbEncrypted": …}` 信封，任何「取成字符串」的转换都会把信封写成空串、直接毁掉登录态。本版把 token 存成 JSON 值，只做搬运。
4. **写后校验 + 清退出标记**。写完立刻回读按值比较 token；再删除 `*.info.logged-out`（存在该标记时客户端会忽略凭据，即使认证文件是好的）。
5. **SQLite 而不是整文件 JSON**。单条账号的增删改不再重写整个账号库，切换日志与界面设置也有了落地位置（WAL 模式，写操作不会因为界面同时在读而卡住）。
6. **egui 而不是 WebView**。没有 WebView2 运行时依赖，启动更快、安装包更小、不需要 IPC 序列化层。
7. **旧版凭据只升不降**（0.3.0）。同步 `accounts.json` 时，只有旧版到期时间更晚才覆盖凭据，避免拿旧 token 冲掉本程序刚写入的新凭据。

## 构建

```bash
cargo build --release
```

产物：`target/release/wb-switcher.exe`（Windows）。`rusqlite` 用 bundled 特性，不依赖系统 SQLite。Windows 下 `build.rs` 通过 `embed-resource` 调用 Windows SDK 的 `rc.exe` 嵌入 exe 图标；缺少资源编译器时只给出 cargo 警告、不阻断构建。

依赖：Rust 1.85+（本项目在 1.100 上验证）。

重新生成图标（可选）：

```bash
python scripts/make_icon.py   # 需要 Pillow
```

## 使用

1. 先在 WorkBuddy 客户端登录一个账号
2. 打开 wb-switcher → 「导入本机登录」（国际版点「导入国际版」）
3. 换一个账号登录客户端后再次导入，账号库就有两条
4. 点任意账号的「切换」，勾选「关闭客户端」「备份」「重启客户端」后确认（Enter 确认 / Esc 取消）

「显示」字段决定卡片标题显示邮箱、昵称、手机号还是备注——在卡片「更多 → 显示字段」里调整，只影响界面，不影响写入的凭据。

设置页可以：切换主题（跟随系统 / 浅色 / 深色）、调整切换默认勾选、手动指定或探测客户端路径、查看数据位置与版本检查。

## 命令行

```bash
wb-switcher --status          # 本机当前登录的账号
wb-switcher --list            # 账号库列表（id / 档位 / 名称 / uid / 到期剩余，标「← 当前」）
wb-switcher --switch <账户>   # 直接切换：支持 id、uid、备注、昵称、邮箱、手机号（模糊匹配）
```

`--switch` 命中多个账号时会列出候选并要求用 id 或 uid 指定，不会擅自切换。

Windows 下程序是 GUI 子系统，命令行模式会挂到父进程控制台再输出。

## 数据位置

| 内容 | 路径 |
|---|---|
| 账号库 | `~/.wb-switch/wb-switcher.db` |
| 切换前备份 | `~/.wb-switch/backups/` |
| 旧版账号库（只读同步） | `~/.wb-switch/accounts.json` |
| 旧版客户端路径（只读探测） | `~/.wb-switch/workbuddy_exe.json` |
| 国内版登录态 | `%LOCALAPPDATA%\CodeBuddyExtension\Data\Public\auth\workbuddy-desktop.info` |
| 国际版登录态 | `%LOCALAPPDATA%\CodeBuddyExtension\Data\Public\auth\workbuddy-desktop-ai.info` |

macOS 为 `~/Library/Application Support/CodeBuddyExtension/Data/Public/auth/`，Linux 为 `~/.local/share/CodeBuddyExtension/Data/Public/auth/`。可用 `WB_SWITCHER_HOME` / `WB_SWITCHER_DB` 覆盖前两项。

## 安全边界

- 账号库里的 token 是**明文**（或客户端给的加密信封），数据库本身没有加密。「导出」得到的是完整凭据，别分享。
- 本程序只读写本机文件，除版本检查外不发起网络请求，不上传任何凭据。
- 切换前默认备份认证文件，出错可以手动把 `backups/` 里的文件复制回去。

## 许可证

MIT。原项目同样以 MIT 发布，保留其版权声明 `Copyright (c) 2026 wb-switch`。原创图标与 0.3.0 二开改动同样以 MIT 发布。
