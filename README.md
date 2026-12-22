<p align="center"><img src="ui/src/icon.svg" width="78" alt="SaveGit"></p>

<h1 align="center">SaveGit</h1>

<p align="center">Windows 单机游戏存档管理器 · 本地快照 · 退出时备份 · GitHub 私有仓库同步</p>

<p align="center">
  <a href="https://github.com/Zzhgitup/SaveGit/releases/download/v0.1.0/SaveGit-0.1.0-Windows-x64-Setup.exe">下载 Windows x64 安装包</a> ·
  <a href="https://github.com/Zzhgitup/SaveGit/releases/download/v0.1.0/SaveGit-0.1.0-Windows-x64-Portable.zip">免安装版</a> ·
  <a href="https://github.com/Zzhgitup/SaveGit/releases/tag/v0.1.0">版本说明与校验值</a>
</p>

![游戏库，示例数据](docs/library.png)

SaveGit 把一个游戏的存档目录保存为带时间和备注的快照。你可以先离线备份，再将整个快照库同步到自己的 GitHub 私有仓库。使用时无需安装 Git 或搭建服务器。

**0.1.0 预览版** · Windows 10/11 x64 · 依赖 [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/)。程序未进行代码签名。请先用存档副本测试，再用游戏实际读档验证。重要进度应另存独立副本。

安装版仅为当前用户安装，在开始菜单创建快捷方式。免安装版解压后运行即可。两种版本共用本机的快照库。卸载会保留快照、设置及已加密的令牌，如需清除连接信息请先在「云端同步」中断开连接。

## 第一次使用

1. 启动 `SaveGit.exe`。添加游戏，输入游戏名，点击「按名称查找」或手动浏览。仅选择该游戏的存档子目录，文件夹内所有常规文件都会纳入备份。
2. 保持游戏关闭，创建首次备份。点游戏卡片可查看快照历史，点击单条快照可查看文件名、大小并校验内容。
3. 如需自动备份，选择游戏**实际进程的 EXE** 并勾选退出时备份。SaveGit 每两秒检查一次进程，观察到游戏退出且至少五秒没有重新运行后尝试创建快照。请保持程序运行，可最小化。关闭窗口即停止监测。
4. 要做恢复演练，在游戏设置中将目录改为一个专用的空文件夹。点击某份快照，选择「恢复此快照」，确认目标。检查无误后将游戏设置改回原目录。

「按名称查找」仅检查常见位置下的文件夹名，包括文档、Saved Games、AppData、公共文档。可尝试游戏英文名。不同发行版本的存档位置可能不同，务必核对实际路径。每个游戏条目支持一个目录，多目录可分条目添加。

<details><summary>查看首次使用和添加界面</summary>

![欢迎页](docs/welcome.png)
![添加游戏](docs/add.png)

</details>

## 云端备份与换机

1. 在 GitHub 新建**独立的私有仓库**，保持为空或仅包含 README.md。请勿使用公开的代码仓库、Fork 或他人的仓库。
2. [创建细粒度访问令牌](https://github.com/settings/personal-access-tokens/new)，设置有效期，只选这一个存档仓库，授予 Contents 读写权限。无需授予 Actions 或管理权限。
3. 在「云端同步」中填写 `用户名/仓库名` 和令牌。确认后执行双向同步。可选在手动或退出游戏备份后自动同步。网络失败后本地快照会保留，联网后再次点击「保存并同步」。
4. 在新电脑上先连接同一个私有仓库。下载后从游戏库选择「关联目录」，再选本机游戏版本对应的快照手动恢复。建议先恢复到空目录校验，避免与另一份进度混淆。

同步采用追加模式，合并两端的快照集合。多台电脑产生的不同快照都保留，远端分支并发变化会中止本次提交，重新同步即可。**同步不会自动写入游戏目录**。断开连接只清除本机保存的地址和令牌，需要撤销访问权时请在 GitHub 中撤销令牌。

## 数据与限制

- 本地目录为 `%LOCALAPPDATA%\SaveGit\Library`。文件内容按 SHA-256 去重，快照清单是独立 JSON 文件。配置和本机路径位于 library.json。令牌以当前用户的 Windows DPAPI 加密保存。
- 私有仓库收到的是**整个快照库**，包括已取消关联的游戏、历史版本、游戏名、备注、相对路径和存档内容。远端没有额外加密。绝对路径配置、令牌和游戏程序不会作为配置上传。部分游戏的存档文件本身可能含账号信息或路径。
- 恢复前校验快照，为非空目标生成安全副本。在目标磁盘暂存后替换同名文件，保留其他文件。普通写入错误会尝试回滚。意外断电后，如发现 `.savegit-restore-*`，先复制整个目录到安全位置，核对其中 old 目录和恢复前快照，再将暂存目录移出游戏目录。恢复期间请勿启动游戏。
- 快照不保留空文件夹、文件时间和 ACL。出于安全考虑，拒绝链接、重叠目录、常见可执行文件和敏感文件。未配置 EXE 时请自行确认游戏已退出。二进制完整性校验不能判断游戏是否能读档。
- 每份快照最多 20,000 个文件、8 MiB 清单。单文件超过 100 MiB 会阻止整个云同步，本地可继续备份。版本不会自动删除，大型存档请留意磁盘与 [GitHub 仓库限制](https://docs.github.com/en/repositories/working-with-files/managing-large-files/about-large-files-on-github)。
- 本版不含注册表备份、自动合并游戏进度、用户自定义分支、系统托盘或开机自启。

## 从源码构建

需要 Go 1.26、Node.js 22.12+（推荐 24）和 npm。Windows x64 在源代码目录的 PowerShell 中运行以下命令。构建脚本安装锁定的前端依赖，生成图标资源，运行 Go 测试并生成 `out/SaveGit.exe`。

```powershell
.\build.ps1
```

生成安装包和免安装版时，先运行上面的构建脚本，再使用 Inno Setup 7.1.1 的 ISCC.exe 运行打包脚本。若编译器未加入 PATH，请用 `-Compiler` 传入 ISCC.exe 完整路径。输出位于 `out/release/`。

```powershell
.\packaging\package.ps1
```

在 Linux 上交叉编译：

```sh
npm --prefix ui ci
npm --prefix ui run build
go test ./...
go run github.com/akavel/rsrc@v0.10.2 -arch amd64 -ico docs/icon.ico -manifest docs/windows.manifest -o resources_windows_amd64.syso
GOOS=windows GOARCH=amd64 CGO_ENABLED=0 go build -trimpath -buildvcs=false -tags desktop,production -ldflags '-s -w -H windowsgui' -o out/SaveGit.exe .
```

前端测试运行生产构建，通过模拟桌面接口验证界面。无需真实存档或 GitHub 凭据。

```sh
cd ui
npm ci
npm run build
npx playwright install chromium
npm test
```

后端使用 Wails、Go 和 GitHub Git Database API，前端使用 Vue 3 和 Lucide。快照读写在 `internal/vault`，同步在 `internal/cloud`，进程检测在 `internal/watch`。贡献时请使用模拟数据，切勿提交令牌、个人存档或本机路径。报告问题时请附系统版本、预期结果和复现步骤。

## 许可

[MIT](LICENSE) · [第三方组件声明](THIRD_PARTY_NOTICES.txt)
