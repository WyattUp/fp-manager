# FP Manager（指纹环境管理）

<p align="center">
  <strong>面向 <a href="https://github.com/adryfish/fingerprint-chromium">fingerprint-chromium</a> 的轻量级 Windows 桌面环境管理器。</strong>
</p>

<p align="center">
  <a href="./README.md">English</a> | 简体中文
</p>

---

**FP Manager** 用来替代容易写错、难以维护的桌面 `.bat` 启动脚本：基于 **Tauri 2（Rust）+ Vue 3 + TypeScript**（零第三方 UI 组件库），在一个轻量原生窗口里集中管理每个指纹环境的种子、数据目录、代理、语言与时区，实现一键启动、切换、关闭、备份与迁移。

<!-- 在 docs/images/ 放入脱敏演示截图后取消注释（详见 docs/images/README.md）：
![FP Manager 主界面](./docs/images/main-list.png)
-->

## 为什么需要 FP Manager？

你可能注意到浏览器右上角自带“添加配置文件（Add Profile）”功能，**为什么不能直接用它管理多指纹？**

- **命令行参数是主进程级的**：`fingerprint-chromium` 的 `--fingerprint`、`--fingerprint-platform`、`--timezone`、`--lang`、`--proxy-server` 均作用于**浏览器主进程**。
- **原生多 Profile 共享进程**：同一个 `--user-data-dir` 下的多个原生 Profile 共用同一主进程与 `Local State`，不仅无法分配不同种子和代理，后发起的启动参数还会被已运行的主进程静默忽略。
- **真正的指纹隔离**：必须为每个环境分配独立的 `--user-data-dir`、不重复的 `--fingerprint` 种子并以独立主进程启动。FP Manager 自动强制校验这些约束——拒绝重复种子、拒绝共用目录，并在目录已被其他程序占用时拒绝启动。

> [!TIP]
> 在通过 FP Manager 启动的浏览器中，请**不要**再使用右上角 Chromium 原生的“添加用户”功能；需要新环境时请回到 FP Manager 中新建，以确保隔离彻底。

## 核心功能

- **环境列表与状态监控**：实时识别每个环境的运行状态（`在用` / `占用` / `未启动` 与 PID）、种子、平台/语言/时区、代理和上次启动时间；支持侧栏分组、仅看在用筛选、实时搜索（`Ctrl+F`）和表头排序。
- **启动前安全守卫**：内核文件缺失时拒绝启动；已在运行的环境点击「切换」直接将窗口切到前台；数据目录被别的程序占用时拒绝启动（避免启动参数静默失效）。
- **优雅关闭 + 强制结束兜底**：默认向可见窗口发送 `WM_CLOSE` 正常刷盘退出；遇后台卡死或无窗口驻留时，可在「更多」菜单通过二次确认强制结束对应数据目录的主进程。
- **输入历史与内置常用项**：语言、`Accept-Language`、时区、代理、平台版本、品牌版本输入框自动记录保存过的历史，支持单条删除（`×`）且不影响已有环境。
- **平滑迁移与跨机备份**：
  - **导入 `.bat` / `.cmd`**：自动解析旧启动脚本（兼容 UTF-8 / GBK、跳过 `rem`/`::` 注释与重定向、展开 `%~dp0` 与环境变量），无法识别的标志自动保留至“额外启动参数”。
  - **未登记目录自动发现**：扫描环境根目录下已存在的 Chromium 数据目录，一键登记；目录名为 `profile-<数字>` 时自动沿用该数字作为种子，指纹保持不变。
  - **JSON 配置导出 / 导入**：一键备份与恢复环境列表、默认参数和输入历史，导入时自动跳过冲突项并汇总报告。
- **桌面快捷方式与系统托盘**：
  - 一键在桌面创建 `.lnk` 快捷方式（执行 `fp-manager.exe --launch "<环境ID>"`；管理器未打开时仅拉起浏览器后立即退出，不常驻后台）。
  - 支持关闭窗口最小化到托盘，托盘菜单可直接启动环境。
- **防写坏本地存储**：配置采用“独立临时文件写入 + 原子替换”；若配置文件意外损坏，程序自动进入只读保护状态，绝不覆盖原文件。
- **内置中英文双语界面**：侧栏底部或设置抽屉一键切换简体中文 / English，同步更新主界面、窗口标题与系统托盘菜单。

## 系统要求与快速上手

### 运行环境
- **操作系统**：Windows 10 / Windows 11（x64）*（v1 专注 Windows，平台相关实现已收拢至独立边界模块，欢迎 macOS / Linux PR）*
- **WebView2 Runtime**：Windows 11 与新版 Windows 10 已内置
- **浏览器内核**：[`adryfish/fingerprint-chromium`](https://github.com/adryfish/fingerprint-chromium/releases) *（本工具不内置内核，请自行下载）*

### 使用步骤
1. 前往 [GitHub Releases](https://github.com/WyattUp/fp-manager/releases) 下载最新版：
   - **安装版**：`FP Manager_<版本号>_x64-setup.exe`（NSIS 安装包），或
   - **便携版**：`fp-manager-<版本号>-windows-x64-portable.zip`（解压后直接运行 `fp-manager.exe`）。
2. 从 [`adryfish/fingerprint-chromium`](https://github.com/adryfish/fingerprint-chromium/releases) 下载 Windows 版本内核并解压到固定目录（例如 `C:\Tools\fingerprint-chromium\`）。
3. 打开 **FP Manager** → 进入 **设置（`Ctrl+,`）** → 选择内核目录中的 `chrome.exe`。
4. 点击 **新建环境（`Ctrl+N`）** 或 **导入 bat** 即可开始使用。

## 升级内核

1. 关闭所有正在运行的指纹浏览器环境。
2. 下载新版 `fingerprint-chromium` 并解压覆盖到原内核目录（保持 `chrome.exe` 路径不变）。
3. 回到 FP Manager，侧栏会自动从目录中的 `.manifest` 读取更新后的内核版本号。

## 数据位置

| 内容 | 默认路径 |
| --- | --- |
| 配置与环境列表 | `%APPDATA%\app.fpmanager\store.json` |
| 环境数据目录（默认） | `%LOCALAPPDATA%\fingerprint-chromium\profile-<种子>` |

## 快捷键

| 快捷键 | 说明 |
| --- | --- |
| `Ctrl + F` | 聚焦搜索框 |
| `Ctrl + N` | 新建环境 |
| `Ctrl + ,` | 打开设置 |
| `Ctrl + S` | 在编辑 / 设置抽屉中快速保存 |
| `Esc` | 清除搜索或关闭当前抽屉 / 弹窗 |

## 从源码构建

前置依赖：[Node.js](https://nodejs.org/) 20+、[Rust](https://rustup.rs/) stable、Visual Studio Build Tools（C++ 桌面工作负载 + Windows SDK）。

```powershell
npm install
npm run build                  # 前端类型检查（vue-tsc）+ Vite 构建
npx tauri dev                  # 启动开发模式
npx tauri build                # 构建 NSIS 安装包与正式版可执行文件
cd src-tauri; cargo test       # 运行 Rust 单元测试
```

## 免责声明与开源协议

- **独立第三方工具**：本项目仅为桌面启动与配置管理工具，与 `adryfish/fingerprint-chromium`、`ungoogled-chromium` 及 Chromium 项目无任何官方隶属或背书关系。
- **不内置浏览器二进制**：仓库不包含任何浏览器内核文件，请直接从上游官方 Release 获取。
- **开源协议**：采用 [MIT License](./LICENSE) 开源。
