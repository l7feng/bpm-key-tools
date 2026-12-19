# AGENTS.md — BPM Key Tools 协作与发版约定

本文件给后续接手的人/Agent 使用，只写现状与硬约束；面向使用者的口径见 [`README.md`](README.md)。

音频 BPM 与调性识别桌面工具：Tauri 2 + React 19 + TypeScript + Vite，Rust 侧自带 DSP 内核（自写 FFT + symphonia 解码），模型引擎为可选外部 runner。单文件 release（`src-tauri/tauri.conf.json` 中 `bundle.active=false`，不出安装包）。当前版本 `0.4.3`。

## 目录职责

- `src/`：React + TypeScript 前端（`App.tsx` 复核队列与扫描/试听流程、`Waveform.tsx` 波形画布、`mock.ts` 演示数据、`styles.css` 设计令牌），构建产物 `dist/` 可再生、不手改、不进版本库。
- `src-tauri/src/`：Rust 后端——`main.rs`（扫描 / 波形峰值 / 元数据写回 / 拖放 / `app_info` / `analyze_file`）、`analysis.rs`（DSP 内核与单元测试）、`model_engine.rs`（外部 runner 调用）、`paths.rs`（数据根与旧配置接管）。
- `src-tauri/capabilities/`：Tauri 权限声明，改动需同步后端命令清单；`src-tauri/icons/`、`assets/icons/` 为图标母版与多尺寸 ICO。
- `src-tauri/target/`、`src-tauri/gen/`、`cli/target/`、`node_modules/`、`dist/`：生成物，可再生、不手改、不进版本库。
- `cli/`：无界面批量分析器 `bpmkey-cli`，用 `#[path]` 直挂 `src-tauri/src/analysis.rs`（无算法副本），独立 crate，不参与 tauri 打包；说明见 `cli/README.md`。
- `engine/`：模型引擎接入层——`model_runner.py`（参考 runner：numpy mel + onnxruntime）、`spec.example.json`、`models/`（入仓的 Basic Pitch ONNX 与 `spec.json`）、`README.md`（配置、输出契约、权重许可）。
- `eval/`：评测基线——合成信号生成、经典 DSP 基线、指标脚本、`real-manifest.json` 与 `results/`（可复现报告）。
- `assets/`：品牌图、`icons/`、UCS 分类表、评测样例。
- `scripts/build.ps1`：唯一构建入口（固化便携 Rust 工具链，检查退出码与产物时间戳）。
- `public/`：Vite 静态资源；`Temp/`：一次性产物（`.gitignore` 忽略，只留 `.gitkeep`）。
- 仓库根只放工程配置与文档（`.gitignore`、`package.json`、`package-lock.json`、`index.html`、`tsconfig.json`、`README.md`、`CHANGELOG.md`）。

## 命名

- 仓库名 `bpm-key-tools`；npm 包名与 crate 名均为 `bpm-key-tool`（单数）。
- 构建产物 `src-tauri\target\release\bpm-key-tool.exe`；交付产物名 `BPM Key Tools.exe`（`productName` 为 `BPM Key Tools`）；应用标识 `local.bpmkeytool.desktop`。
- CLI 产物 `cli\target\release\bpmkey-cli.exe`。
- 主分支 `main`，发版标签 `vX.Y.Z`。
- 版本号不写进目录名与文件名，由三处版本声明与 tag 承载。

## 分支与提交信息

- trunk-based：改动直接提交到 `main`，不长期开分支；一次提交只含一个完整目的，可单独回滚。
- 提交信息用中文，现状写法为 `<type>: <主题>`（如 `chore: …`、`docs: …`）或 `<版本号>: <主题>`；格式化/搬文件不与功能混提。
- 远端为 `origin` → `https://github.com/l7feng/bpm-key-tools.git`。**未获用户授权不 push、不改写历史、不 force push**。

## 开发与运行

- 环境：Node.js 22+、Rust（`scripts/build.ps1` 内固定 `RUSTUP_HOME` / `CARGO_HOME` 指向 `D:\Ai-Files\Tools\BuildEnv\sfx-tools-rust\`）、MSVC C++ 生成工具、WebView2 Runtime。
- 依赖安装：`npm install`；开发启动：`npm run tauri dev`，或 `npm run dev`（Vite 在 `127.0.0.1:5174`，浏览器里没有 Tauri 命令）。
- 带文件夹启动：`bpm-key-tool.exe "<音频目录>"`，第一个存在的目录参数会被自动扫描。
- 命令行批量：`cli\target\release\bpmkey-cli.exe "<目录>" "<输出.csv>"`，可加 `--jsonl` / `--quiet` / `--apply-tags`。
- 模型引擎可选：配置 `D:\Apps\bpmkeytools\data\model-engine.json`（`BPM_MODEL_CONFIG` 可覆盖），`modelsDir` 里没有 `.onnx` 时判未就绪，界面标灰并给出原因；未配置时不退回 DSP 冒充模型结果。
- 只有「确认并写入」会改原文件（写 TBPM/TKEY）；「标记无法确定」「跳过」不触碰文件。
- 同机协作：不自动启动 GUI、不抢前台与键鼠、不结束用户正在运行的 `bpm-key-tool` 进程；必须目视确认的界面项写进回报待办。

## 构建与打包

- Tauri：`powershell -ExecutionPolicy Bypass -File scripts\build.ps1`，内部执行 `npx tauri build --no-bundle`，产物 `src-tauri\target\release\bpm-key-tool.exe`（单文件，无旁置 DLL）；`bundle.active=false`，不产出安装包。
- `scripts/build.ps1` 失败即以非 0 退出；`npx` 返回 0 但 exe 不存在、或 exe 时间戳未更新都会显式报警，不得把"npx 成功"当成构建成功。
- CLI 单独构建：`cd cli` 后 `cargo build --release --offline`，产物不进 tauri 打包流程。
- 交付位置 `D:\Apps\bpmkeytools\app\`：`BPM Key Tools.exe`、`BPM Key Tools.ico`、`README.md`、`SHA256SUMS.txt`。
- 本机 Rust 测试与构建需要 MSVC 环境（`cl`/`link` 在 PATH）与便携工具链的 `RUSTUP_HOME` / `CARGO_HOME`；两者缺一都会在编译期直接失败。

## 版本与发版

- SemVer（`MAJOR.MINOR.PATCH`）：日常开发/调试不动版本号，更新交付版才发版；新功能升 MINOR，纯修复/文案升 PATCH。
- 版本同步点（三处为准）：`package.json`、`src-tauri/Cargo.toml`、`src-tauri/tauri.conf.json`；并同步 `package-lock.json`、`src-tauri/Cargo.lock` 的 `bpm-key-tool` 包版本、`README.md` 与 `CHANGELOG.md`。
- `CHANGELOG.md` 为表格形态（日期 / 提交 / 说明），最新在上；不发布没有 CHANGELOG 条目的版本。
- 发布顺序：测试 → `scripts\build.ps1` → 校验产物（退出码、字节数、时间戳、SHA256）→ 备份旧版 → 覆盖 `D:\Apps\bpmkeytools\app\` → 重算 `SHA256SUMS.txt` → 回报。
- 覆盖失败或 exe 被占用时中止并如实回报，不结束用户进程。

## 运行数据落点

- 数据根固定 `D:\Apps\bpmkeytools\data\`（`src-tauri/src/paths.rs`，`BPM_DATA_DIR` 可覆盖）：`model-engine.json`（模型引擎配置）、`models\`（可选权重与 `spec.json`）、`webview\EBWebView\`（WebView2 用户数据）。
- 引导配置即使改了数据根也从 `paths.rs` 的默认路径读取；旧 `%APPDATA%\BPM Key Tools\model-engine.json` 与 `%LOCALAPPDATA%\local.bpmkeytool.desktop\EBWebView` 在新位置缺失时首次启动自动复制接管。
- 界面不存业务数据：分析结果只在内存里，写回只改音频标签。
- 源码仓内不落运行数据；`eval/results/` 只放可复现的评测报告。

## 禁止进仓与禁止改动

- 禁止进仓（`.gitignore` 已覆盖）：`node_modules/`、`dist/`、`src-tauri/target/`、`cli/target/`、`src-tauri/gen/`、`*.log`、`*.bak-*`、`Temp/*`、`__pycache__/`、`.venv/`。
- 不手改：`dist/`、`src-tauri/target/`、`src-tauri/gen/`、`cli/target/`、`node_modules/`。
- 锁文件（`package-lock.json`、`src-tauri/Cargo.lock`、`cli/Cargo.lock`）只在版本同步或依赖变更时改，不手工编辑。
- `engine/models/` 的权重与 `spec.json`、`eval/real-manifest.json` 是评测与模型的基准数据，改动须单独说明来源与许可。
- 判据：一条路径能否进仓，看它能否由仓库内容确定性重建。

## 常用命令

- 依赖安装：`npm install`。
- 前端构建与类型检查：`npm run build`（`tsc && vite build` → `dist/`）。
- Rust 单测（需 MSVC + 便携工具链）：
  ```powershell
  $env:PATH = "D:\Ai-Files\Tools\BuildEnv\sfx-tools-rust\cargo\bin;" + $env:PATH
  $env:RUSTUP_HOME = "D:\Ai-Files\Tools\BuildEnv\sfx-tools-rust\rustup"
  $env:CARGO_HOME = "D:\Ai-Files\Tools\BuildEnv\sfx-tools-rust\cargo"
  cd src-tauri; cargo test --offline
  ```
  当前基线：14 passed / 0 failed / 3 ignored（ignored 为两个真实格式冒烟用例与 `eval_real_manifest` 评测 harness）。
- 真实格式冒烟（手动，`BPM_WAVE_SAMPLE_DIR` 指向样本目录）：`cargo test --offline analyze_real_files -- --ignored --nocapture`、`cargo test --offline waveform_real_files -- --ignored --nocapture`。
- 真实素材评测：`cargo test --offline eval_real_manifest -- --ignored --nocapture`，或 `python eval/evaluate.py --out eval/results`。
- 构建：`powershell -ExecutionPolicy Bypass -File scripts\build.ps1`；CLI：`cd cli; cargo build --release --offline`。
- 收尾：清掉 `Temp/` 与一次性日志，仓库内不留构建产物（`src-tauri/target/`、`cli/target/` 已在忽略列表）。
