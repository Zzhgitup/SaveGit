<p align="center">
  <img src="ui/assets/icon.svg" width="80" height="80" alt="">
</p>

<h1 align="center">SaveGit</h1>
<p align="center"><strong>在剧情分岔前留个存档，随时回来走另一条路。</strong></p>
<p align="center">Windows 单机游戏存档管理器 · 本地快照 · 恢复预览 · 可选 GitHub 私有仓库同步</p>
<p align="center">
  <a href="https://github.com/Zzhgitup/SaveGit/actions/workflows/windows.yml"><img src="https://github.com/Zzhgitup/SaveGit/actions/workflows/windows.yml/badge.svg?branch=main" alt="Windows 构建和测试"></a>
  <a href="https://github.com/Zzhgitup/SaveGit/releases/tag/v0.2.0"><img src="https://img.shields.io/badge/v0.2.0-preview-0969da" alt="v0.2.0 预览版"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-216e39" alt="MIT 许可证"></a>
</p>
<p align="center">
  <a href="https://github.com/Zzhgitup/SaveGit/releases/download/v0.2.0/SaveGit-0.2.0-Windows-x64-Setup.exe"><strong>下载安装包</strong></a>　·　
  <a href="https://github.com/Zzhgitup/SaveGit/releases/download/v0.2.0/SaveGit-0.2.0-Windows-x64-Portable.zip">下载免安装版</a>　·　
  <a href="https://github.com/Zzhgitup/SaveGit/releases/download/v0.2.0/SHA256SUMS.txt">SHA-256 校验值</a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/dark.png">
  <img src="docs/library.png" alt="SaveGit 游戏库。点击封面查看快照历史，点击备份为当前进度创建快照。">
</picture>

**SaveGit 把一个游戏存档文件夹保存为带时间和备注的快照。** 本地备份、校验和恢复都可以离线使用，无需注册账号或安装 Git。想换台电脑继续玩时，再连接自己的 GitHub 私有仓库。

## v0.2.0 有什么新变化

- **游戏库重新设计。** 网格和列表可以随时切换。收藏常玩的游戏，按最近备份、添加顺序、名称或快照数量排序。外观跟随系统切换深浅色。
- **找回某个进度更快。** 给重要快照加书签，按游戏、备注或同步状态筛选。文件清单可以搜索，长列表按需加载。
- **确认后再回档。** 恢复前分组查看将覆盖、新增和保留的文件。预览后如果目标目录或内容发生变化，SaveGit 会停止写入。
- **用 Rust 重写。** 桌面端使用 Tauri 2，界面由 Yew 编译到 WebAssembly。沿用 v0.1.0 的本地快照格式和云端 `savegit-v1` 目录。

<details>
<summary>查看首次启动、添加游戏和单款游戏的快照历史</summary>

![首次使用时可添加游戏、导入云端快照或查看帮助](docs/welcome.png)
![选择存档目录后显示文件数及大小，可选游戏程序和封面](docs/add.png)
![单款游戏详情中可搜索备注、查看历史、备份和修改设置](docs/game.png)

截图使用模拟数据。内置的 6 款风景封面随程序提供，无需联网下载。

</details>

## 下载与升级

适用于 **Windows 10 / 11 x64**，需要 [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/)。当前为未签名的预览版，Windows 可能提示未知发布者。请从[项目发布页](https://github.com/Zzhgitup/SaveGit/releases/tag/v0.2.0)下载，核对文件名和 SHA-256 后再运行。

| 版本 | 使用方法 |
| --- | --- |
| [安装版](https://github.com/Zzhgitup/SaveGit/releases/download/v0.2.0/SaveGit-0.2.0-Windows-x64-Setup.exe) | 仅为当前用户安装，从开始菜单启动，可选创建桌面快捷方式。 |
| [免安装版](https://github.com/Zzhgitup/SaveGit/releases/download/v0.2.0/SaveGit-0.2.0-Windows-x64-Portable.zip) | 完整解压到独立目录，运行 `SaveGit.exe`。 |
| [旧版 v0.1.0](https://github.com/Zzhgitup/SaveGit/releases/tag/v0.1.0) | 需要回退时可重新下载。切换版本前先退出正在运行的 SaveGit。 |

**从旧版升级**时，先关闭游戏与 SaveGit，另存一份游戏存档和 `%LOCALAPPDATA%\SaveGit\Library`，再运行新版。原来的游戏、快照和连接设置会从该目录读取，无需导入。安装版和免安装版共用同一份本地数据。只复制 EXE 不会带走快照。卸载会保留快照库、设置和加密保存的令牌。

<details>
<summary>在 PowerShell 中核对下载文件</summary>

在下载目录执行以下命令，与 [SHA256SUMS.txt](https://github.com/Zzhgitup/SaveGit/releases/download/v0.2.0/SHA256SUMS.txt) 中对应文件的值逐项核对。

```powershell
Get-FileHash .\SaveGit-0.2.0-Windows-x64-* -Algorithm SHA256
```

</details>

## 第一次备份

1. 在游戏内存一次档并退出。按 `Ctrl + N` 添加游戏，填写名称，点击「按名称查找」或「浏览」。
2. 只选这款游戏的**存档子目录**，核对文件数和大小。所有子目录都将纳入备份。勾选「立即创建首次备份」，点击「添加游戏」。
3. 点开刚创建的快照，查看文件清单，点击「校验快照」。以后在关键节点点「备份」，写下“进入最终章前”等便于查找的备注。

校验会检查文件内容和快照记录是否一致。游戏版本、模组和账号也会影响读档，第一次使用时建议保留独立副本并在游戏里实际读档验证。

<details>
<summary>找不到存档目录</summary>

尝试输入英文名或开发商名称。也可以按 `Win + R` 分别打开以下位置，按修改时间查找刚保存的文件。

```text
%USERPROFILE%\Saved Games
%USERPROFILE%\Documents\My Games
%USERPROFILE%\Documents
%APPDATA%
%LOCALAPPDATA%
%USERPROFILE%\AppData\LocalLow
%PUBLIC%\Documents
```

有些游戏将存档放在安装目录下的 `Save` 或 `Saves`。每个条目关联一个本地目录。多个互不重叠的目录可以分别添加。请勿选择整个用户目录或含私人资料的文件夹。

</details>

### 退出游戏后自动备份

在「游戏设置」中选择**实际运行的游戏 EXE**，打开「退出游戏后自动备份」。启动器可能先于游戏退出。保持 SaveGit 运行即可，可以最小化。关闭窗口会停止监测。

SaveGit 每两秒检查一次进程。检测到游戏退出且至少五秒没有重启后，它会尝试备份。没有设置 EXE 时，请自行确认游戏已关闭。

## 恢复进度

打开快照详情，点击「恢复此快照」。先看清**目标目录**，再检查下面的三组文件。

| 分组 | 确认后会发生什么 |
| --- | --- |
| 覆盖 | 同名文件替换为所选快照的内容。 |
| 新增 | 把本机缺少的文件写入对应子目录。 |
| 保留 | 只在本机存在的其他文件原样保留。 |

![深色外观下的恢复预览，显示目标目录、三组文件和独立确认选项](docs/restore.png)

确认退出游戏并勾选确认框后，点击「确认恢复」。程序会校验所选快照，对非空目录先创建「恢复前自动备份」，再写入存档。选错进度时，可以用该备份恢复原有文件。恢复时新增的文件不会随之自动删除。

> [!TIP]
> 想先演练一次，可以把游戏关联到独立的空目录，恢复并检查文件，然后将路径改回实际存档位置。使用 Steam Cloud 等服务时，请留意游戏启动时的云端冲突提示。

## 换台电脑继续玩

**同步只合并快照历史。** 只有在本机执行恢复，才会把快照内容写到游戏存档目录。来自不同电脑的进度都会保留。

1. [新建 GitHub 私有仓库](https://github.com/new?visibility=private)，保持为空或只添加 `README.md`。请使用专用仓库，公开仓库、Fork 和已归档仓库无法使用。
2. [创建细粒度访问令牌](https://github.com/settings/personal-access-tokens/new)。在 **Only select repositories** 中只选这个存档仓库，将 **Contents** 设为 **Read and write**，设置合理的有效期。
3. 在「云端同步」中填写 `用户名/仓库名` 和令牌，点击「连接并同步」，核对目标后点击「开始同步」。可按需打开自动同步。确认目标快照已显示「已同步」。
4. 在另一台电脑连接同一仓库并同步。找到导入的游戏，点击「关联目录」，指定这台电脑上的存档目录，再选择快照进行恢复。

> [!IMPORTANT]
> 同步范围是**整个快照库**，包括已取消关联游戏的快照。游戏名、备注、文件相对路径及内容会以明文存入私有仓库。请在同步前检查是否含账号或其他私人数据。不要把存档放进这个公开的源码仓库。

## 数据与常见问题

| 问题 | 说明 |
| --- | --- |
| 文件存在哪里？ | `%LOCALAPPDATA%\SaveGit\Library` 中的 `snapshots` 保存清单，`objects` 按 SHA-256 去重。不会自动清理历史版本，请留意磁盘空间。 |
| 如何取消关联或移除令牌？ | 在「游戏设置」中取消关联会停止监测并清除本机路径，存档和快照仍会保留。令牌经当前 Windows 用户的 DPAPI 加密，保存在 `library.json`。在「云端同步」中断开连接可清除本机连接信息，撤销令牌请到 GitHub 设置。 |
| 为什么不能备份？ | 空目录、目录重叠、链接、部分程序和敏感文件会阻止备份。每份快照最多 20,000 个文件，清单上限 8 MiB。 |
| 个别快照清单损坏怎么办？ | 其余快照仍可浏览和恢复。先备份整个快照库，再按提示核对损坏的清单并从可信副本恢复。修复前会停止整库同步。 |
| 上传失败怎么办？ | 本地快照会保留。检查网络、令牌和仓库权限，再点击「保存并同步」。任一文件超过 100 MiB 会阻止整个库同步，暂不支持 Git LFS。参阅 [GitHub 文件限制](https://docs.github.com/en/repositories/working-with-files/managing-large-files/about-large-files-on-github)。 |
| 恢复时断电怎么办？ | 一般写入错误会尝试回滚。发现 `.savegit-restore-*` 时，先将整个存档目录复制到安全位置，核对暂存目录中的 `old` 与恢复前快照，再将暂存目录移出存档目录。 |

备份只包含文件内容和相对路径。空目录、文件时间、访问控制列表和注册表存档不在备份范围内。书签、排序、侧栏和视图偏好仅保存在本机。

## 快捷键

| 按键 | 操作 | 按键 | 操作 |
| --- | --- | --- | --- |
| `Ctrl + N` | 添加游戏 | `Ctrl + F` | 搜索当前列表或快照文件 |
| `Ctrl + B` | 展开或收起侧栏 | `Ctrl + 1 / 2 / 3 / 4` | 游戏库、收藏、历史、同步 |
| `Alt + ←` | 从游戏详情返回 | `Ctrl + ,` | 设置与帮助 |

## 开发与构建

Windows x64 需要 Rust stable（MSVC 工具链和 Visual Studio C++ 生成工具）、Node.js 24、npm 及 WebView2。请在项目根目录打开 PowerShell。

```powershell
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.131 --locked
.\build.ps1
```

[构建脚本](build.ps1) 安装锁定的前端依赖、编译 Rust 界面、运行测试并生成 `out\SaveGit.exe`。安装 Inno Setup 7.1.1 后可执行 `.\packaging\package.ps1`。若 `ISCC.exe` 不在 PATH 中，用 `-Compiler` 指定路径。安装包、免安装包和校验值位于 `out\release\`。

<details>
<summary>本地测试、生成截图和 Linux 交叉编译</summary>

以下命令在安装 Rust、WebAssembly 目标、对应版本的 wasm-bindgen CLI 和 Node.js 后执行。界面测试使用模拟桌面接口。同步测试使用本地 HTTP 服务，无需真实存档或 GitHub 令牌。

```sh
cargo fmt --all -- --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
npm --prefix ui ci
npm --prefix ui run build
cd ui
npx playwright install chromium
npm test
cd ..
```

在 `ui` 目录设置 `SAVEGIT_SHOTS=1` 后运行 `npm test` 可以更新 `docs` 中的示例截图。已有 Chromium 时可以用 `CHROMIUM_BIN` 指定可执行文件。

Linux 主机还需安装 LLVM-MinGW 并将其 `bin` 目录加入 PATH。先按上面的步骤生成 `ui/dist`，再运行以下命令。

```sh
rustup target add x86_64-pc-windows-gnullvm
cargo build --locked --release --target x86_64-pc-windows-gnullvm -p savegit
dist=target/x86_64-pc-windows-gnullvm/release
loader=$(find "$dist/build" -type f -path '*/out/x64/WebView2Loader.dll' -print -quit)
cp "$loader" "$dist/WebView2Loader.dll"
```

交叉编译的 GNU 版本需要把 `WebView2Loader.dll` 和 `savegit.exe` 放在同一目录。下载页的 Windows MSVC 构建已静态链接该加载器，无需手动复制。两种构建都需要安装 WebView2 Runtime。

[Windows 工作流](.github/workflows/windows.yml) 使用原生 MSVC 构建，检查 WebView2 内的备份、预览与恢复流程，并测试安装、卸载及快照库保留行为。

</details>

[界面设计说明](docs/design.md) · [Rust 界面](ui/src) · [桌面端](desktop/src) · [快照与恢复](crates/core/src/vault) · [云端同步](crates/core/src/cloud)

[反馈问题](https://github.com/Zzhgitup/SaveGit/issues)时，请附上 Windows 版本、复现步骤和实际结果。请用模拟存档复现，移除令牌、账号信息和私人路径。

[MIT 许可证](LICENSE) · [第三方组件声明](THIRD_PARTY_NOTICES.txt)
