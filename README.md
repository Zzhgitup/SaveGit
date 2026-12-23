<p align="center"><img src="ui/src/icon.svg" width="76" alt="SaveGit"></p>
<h1 align="center">SaveGit</h1>
<p align="center">备份 Windows 单机游戏存档，随时回档，换台电脑继续玩。</p>
<p align="center">
  <strong>v0.1.0 预览版 · Windows 10 / 11 x64</strong><br>
  <a href="https://github.com/Zzhgitup/SaveGit/releases/download/v0.1.0/SaveGit-0.1.0-Windows-x64-Setup.exe"><strong>下载安装包</strong></a> ·
  <a href="https://github.com/Zzhgitup/SaveGit/releases/download/v0.1.0/SaveGit-0.1.0-Windows-x64-Portable.zip">下载免安装版</a> ·
  <a href="https://github.com/Zzhgitup/SaveGit/releases/tag/v0.1.0">版本说明</a> ·
  <a href="https://github.com/Zzhgitup/SaveGit/releases/download/v0.1.0/SHA256SUMS.txt">SHA-256 校验值</a>
</p>

SaveGit 会把存档文件夹的当前内容保存为一份**快照**。你可以在剧情分岔前手动备份并写下备注，也可以在退出游戏后自动备份。本地功能可离线使用，无需 GitHub 账号。想跨设备使用时，再连接自己的 GitHub 私有仓库，无需安装 Git 或自建服务器。

![SaveGit 游戏库，使用示例数据展示游戏封面、收藏和最近快照](docs/library.png)

## 下载与安装

| 选择 | 使用方式 |
| --- | --- |
| [安装版](https://github.com/Zzhgitup/SaveGit/releases/download/v0.1.0/SaveGit-0.1.0-Windows-x64-Setup.exe) | 运行安装程序，仅为当前用户安装。从开始菜单启动，可选创建桌面快捷方式。 |
| [免安装版](https://github.com/Zzhgitup/SaveGit/releases/download/v0.1.0/SaveGit-0.1.0-Windows-x64-Portable.zip) | 解压 ZIP 到独立文件夹，运行 `SaveGit.exe`。无需安装开发环境。 |

下载时若遇到 404，请先确认已登录有权访问此仓库的 GitHub 账号。

两种版本共用当前 Windows 用户的本地快照库。**只复制 EXE 或免安装版文件夹不会带走快照**。卸载后会保留快照、设置和加密保存的令牌。

程序依赖 [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/)。此预览版未进行代码签名，Windows 可能提示未知发布者。可在下载目录打开 PowerShell，运行以下命令，将所下载文件的哈希与 [SHA256SUMS.txt](https://github.com/Zzhgitup/SaveGit/releases/download/v0.1.0/SHA256SUMS.txt) 中对应的值逐项核对。

```powershell
Get-FileHash .\SaveGit-0.1.0-Windows-x64-* -Algorithm SHA256
```

## 第一次备份

1. **确认存档位置。** 在游戏里保存一次并退出。打开「添加游戏」，输入游戏名，点击「按名称查找」或「浏览」。只选这款游戏的存档子目录，核对文件数量和大小。该目录下的子文件夹也会纳入备份。
2. **创建快照。** 勾选「立即创建首次备份」，点击「添加游戏」。以后可以在游戏详情中点击「立即备份」，填写「进入最终章前」等备注。
3. **检查备份。** 点开快照，查看文件清单并点击「校验快照」。校验通过说明文件内容与备份时一致。首次使用建议另存一份独立副本，并在游戏内验证能否读档。

游戏库支持网格和列表视图。点击封面上的星标可收藏游戏。按 `Ctrl + N` 添加游戏，在「快照历史」中按 `Ctrl + F` 搜索游戏名或备注。

<details>
<summary>找不到存档？查看搜索范围和添加界面</summary>

按名称查找会匹配常见位置下的文件夹名，可尝试游戏英文名。也可以按 `Win + R` 打开以下位置，查找游戏名或开发商名，再按修改时间核对刚刚保存的文件。

```text
%USERPROFILE%\Saved Games
%USERPROFILE%\Documents\My Games
%USERPROFILE%\Documents
%APPDATA%
%LOCALAPPDATA%
%USERPROFILE%\AppData\LocalLow
%PUBLIC%\Documents
```

部分游戏会写入安装目录下的 `Save` 或 `Saves`。每个游戏条目关联一个目录，多个互不重叠的目录可以分开添加。

![首次使用](docs/welcome.png)
![选择存档文件夹、游戏程序和封面](docs/add.png)

</details>

### 退出游戏时自动备份

在「游戏设置」中选择**实际运行的游戏 EXE**，勾选「退出游戏后自动备份」。启动器或快捷方式可能比游戏更早退出。保持 SaveGit 运行即可，可以最小化，关闭窗口会停止监测。

SaveGit 每两秒检查一次进程。检测到游戏退出且至少五秒没有重新运行后，程序会尝试备份。若未配置 EXE，请在手动备份和恢复前自行确认游戏已关闭。

## 在另一台电脑继续玩

**同步**会合并各台电脑的快照历史。**恢复**才会把所选快照写入游戏目录。两台电脑分别产生的快照都会保留，由你选择要继续的进度。

### 在原电脑上同步

1. [新建 GitHub 仓库](https://github.com/new)，选择 **Private**，保持为空或只添加 `README.md`。使用专门的存档仓库，避免与项目源码混用。公开仓库、Fork 和已归档仓库无法使用。
2. [创建细粒度访问令牌](https://github.com/settings/personal-access-tokens/new)。设置有效期，在 **Only select repositories** 中只选存档仓库，将 **Contents** 设为 **Read and write**。
3. 打开「云端同步」，填写 `用户名/仓库名` 和令牌，点击「连接并同步」。核对目标仓库后点击「开始同步」。如需每次手动或退出游戏备份后自动上传，可勾选「创建快照后自动同步整个快照库」。
4. 确认最新快照旁出现绿色云朵对勾，再切换电脑。网络中断或远端分支发生变化时，本地快照仍会保留。联网后点击「保存并同步」重试。

> [!IMPORTANT]
> 同步范围是**整个快照库**，包括已取消关联的游戏及其历史版本。游戏名、备注、相对路径和存档内容会上传到私有仓库，客户端不会再对它们加密。存档自身可能含有账号信息，请先检查目录内容。

### 在新电脑上恢复

1. 连接相同的私有仓库并同步。已导入的游戏会出现在游戏库中。点击「关联目录」，指定这台电脑上的存档文件夹。
2. 退出游戏，打开「快照历史」，按日期、备注和文件清单确认进度。点击「恢复此快照」，核对目标目录并确认。
3. 启动游戏检查进度。若要先演练，可先关联一个空目录进行恢复，检查文件后再把路径切回游戏实际使用的目录。

同一台电脑回档也使用第 2、3 步。恢复前，SaveGit 会先校验快照，为非空目标目录创建「恢复前自动备份」，再替换同名文件，保留其他文件。如果选错了进度，可恢复这份安全快照中的同名文件。游戏版本、模组或账号不同仍可能影响读档。

## 本地数据与常见问题

| 问题 | 说明 |
| --- | --- |
| 快照存在哪里？ | `%LOCALAPPDATA%\SaveGit\Library`。文件按 SHA-256 去重，清单保存在 `snapshots`，内容保存在 `objects`。版本不会自动清理。 |
| 如何移除凭据？ | 令牌经当前 Windows 用户的 DPAPI 加密，保存在本地 `library.json`。在「云端同步」点击「断开连接」清除本机连接信息。如需撤销令牌，在 GitHub 设置中撤销。 |
| 为什么无法备份？ | 空目录、重叠目录、链接、部分可执行文件和敏感文件会阻止备份。每份快照最多 20,000 个文件，清单上限 8 MiB。 |
| 本地成功但上传失败？ | 快照库中任一文件超过 100 MiB 会阻止整个云同步。本版不支持 Git LFS。另请检查令牌有效期、仓库读写权限及 [GitHub 仓库限制](https://docs.github.com/en/repositories/working-with-files/managing-large-files/about-large-files-on-github)。 |
| 恢复时断电怎么办？ | 普通写入错误会尝试回滚。若发现 `.savegit-restore-*`，先将整个存档目录复制到安全位置，核对暂存目录中的 `old` 和恢复前快照，再把暂存目录移出存档目录。 |

本版仅备份文件内容及相对路径，不保留空目录、文件时间和访问控制列表。暂不支持注册表存档、游戏进度自动合并、手动创建分支、系统托盘或开机自启。

## 从源码构建

Windows x64 需要 Go 1.26、Node.js 22.12 或更高版本（推荐 24）和 npm。在项目根目录打开 PowerShell。

```powershell
.\build.ps1
```

[构建脚本](build.ps1) 会安装锁定的前端依赖、生成图标资源、运行 Go 测试，最终生成 `out\SaveGit.exe`。如需制作安装包，安装 Inno Setup 7.1.1 后运行以下命令。若 `ISCC.exe` 不在 PATH 中，可用 `-Compiler` 指定其完整路径。

```powershell
.\packaging\package.ps1
```

安装包、免安装 ZIP 和 `SHA256SUMS.txt` 位于 `out\release\`。[Windows 构建流程](.github/workflows/windows.yml) 还会验证 WebView2 中的备份与恢复，以及安装、卸载和本地快照库保留行为。查看 [v0.1.0 构建和测试记录](https://github.com/Zzhgitup/SaveGit/actions/runs/51052193810)。

<details>
<summary>Linux 交叉编译与前端测试</summary>

在项目根目录交叉编译 Windows x64 程序。

```sh
npm --prefix ui ci
npm --prefix ui run build
go test ./...
go run github.com/akavel/rsrc@v0.10.2 -arch amd64 -ico docs/icon.ico -manifest docs/windows.manifest -o resources_windows_amd64.syso
GOOS=windows GOARCH=amd64 CGO_ENABLED=0 go build -trimpath -buildvcs=false -tags desktop,production -ldflags '-s -w -H windowsgui' -o out/SaveGit.exe .
```

完成前端构建后运行 Playwright 测试。测试使用模拟桌面接口，无需真实存档或 GitHub 令牌。

```sh
cd ui
npx playwright install chromium
npm test
```

</details>

## 参与项目

桌面程序使用 Go 和 Wails，界面使用 Vue 3 和 Lucide。可从[快照与恢复](internal/vault)、[GitHub 同步](internal/cloud)、[进程监测](internal/watch)和[界面](ui/src)开始阅读源码。

[反馈问题](https://github.com/Zzhgitup/SaveGit/issues)时，请附上 Windows 版本、复现步骤和实际结果。请使用模拟存档，移除令牌、账号信息和私人路径。

[MIT 许可证](LICENSE) · [第三方组件声明](THIRD_PARTY_NOTICES.txt)
