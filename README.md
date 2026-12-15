# BPM Key Tools

独立桌面工具：识别音频的 BPM（Beats Per Minute，每分钟拍数）与调性（musical key，主音与调式），自带界面、可独立分发。

## 职责

对应知识库项目 `D:/1-个人知识库_Vault/5-领域-A/06-软件制作/88-BPM调性识别工具/`。sound-workbench 音乐库只保留「链接到外部工具」入口，不内置分析、不自动写标签。

本仓是**正式产品源码仓**，与 `D:/Ai-Files/Projects/bpm-key-eval/`（一次性评测原型，已迁入本仓 `eval/`）性质不同。

## 现状（截至 2026-12-15）

| 项 | 状态 |
| --- | --- |
| 阶段 | S4 算法接入（0.4.2）：本地 DSP 内核 + 可选模型引擎（外部 runner，Basic Pitch 权重已入仓）；运行数据统一到 `D:\Apps\bpmkeytools\data` |
| 已完成 | 仓骨架、`eval/` 评测基线、Tauri 2 GUI（React + TS）、真实文件夹扫描、文件夹拖入加载、试听与波形预览、既有标签读取、人工判定写入（TBPM / TKEY）、三通道状态展示、操作记录、release 构建、桌面快捷方式；**本地 DSP 分析（BPM / 调性 / 置信度 / 耗时）、算法候选面板与采用、引擎选择器、批量分析**；**真实素材评测 harness**；**模型引擎接入口（外部 runner，配置存在才可选）** |
| 未完成 | 模型引擎的**真实权重与标定**（链路已通、网络代理当前不通，权重未下）、L1 结果库落盘、L2 音乐库标签联动、40 条真实标注集 |
| 算法路线 | **已拍板：默认 DSP 先行，模型作为可选引擎**。`app_info` 的 `model` 引擎按配置返回 `ready`；未配置时界面标灰并给出原因，`analyze_file` 收到 `model` 但无配置会返回可读错误，不会退回 DSP 冒充模型结果。路线对比见知识库 `88-BPM调性识别工具/03-算法接入路线对比.md` |
| 远端 | `https://github.com/l7feng/bpm-key-tools.git`（`origin/main`） |

**列表与卡片里的算法值来自本机 DSP（或已配置的模型引擎）**：分析只产出候选，点「采用」填进输入框，仍需人工复核后才写回原文件；纯音 / 稳态素材 / 弱拍点会明确给 undetermined 并说明原因。

## 技术栈（已裁决）

Tauri 2 + React + Rust。算法内核与界面解耦，只留可插拔接口；界面与算法若跨语言，走独立进程桥。

## 目录

| 路径 | 用途 |
| --- | --- |
| `eval/` | 评测基线：合成信号生成、经典 DSP 基线、指标脚本与可复现报告。自 `D:/Ai-Files/Projects/bpm-key-eval/` 迁入 |
| `src/` | 前端（React 19 + TypeScript）：`App.tsx` 复核队列与扫描/试听流程、`Waveform.tsx` 波形画布、`mock.ts` 演示数据、`styles.css` 设计令牌与样式 |
| `src-tauri/` | Rust 侧：`Cargo.toml`、`tauri.conf.json`、`capabilities/main.json`、`src/main.rs`（扫描 / 波形峰值 / 元数据写回 / 拖放解析 / `app_info` / `analyze_file`）、`src/analysis.rs`（DSP 算法内核，含自写 FFT 与单元测试）、`icons/` |
| `cli/` | 无界面批量分析器 `bpmkey-cli`：`#[path]` 直挂 `src-tauri/src/analysis.rs`，无算法副本；独立 crate，不参与 tauri 打包。见 `cli/README.md` |
| `scripts/build.ps1` | 固化便携 Rust 工具链的构建脚本（检查 `npx tauri build` 退出码与产物时间戳，失败直接 `exit` 非 0） |
| `engine/` | 模型引擎：`model_runner.py`（参考 runner：numpy mel + onnxruntime）、`spec.example.json`、`README.md`（配置、输出契约、权重许可说明） |

## 设计口径

- 强调色只有一套：冷蓝 `#6aa9e0`（描边 `#2f6ea8`、洗底 `#15283a`、hover `#8fc2ec`），与 SFX Tools、7F-IDW 设计系统 `action` 色阶一致。颜色只写在 `styles.css` 的 `:root`，其余样式引用变量，不再写死色值。
- 波形是定位工具，不是电平表：每 10 ms 取声道间最大绝对值，压缩到 480 槽，全曲峰值归一后按 0.6 次幂抬升弱段。

## 算法口径（DSP，0.4.0）

全程无第三方算法依赖：FFT 是自写的迭代 radix-2，解码复用 symphonia（0.3.0 起已在依赖里），新增 crate 数为 0。

**解耦点**：`analyze_file(path, engine)` 是唯一入口。`engine = dsp / default / auto` 走本地内核；`model` 走外部 runner（详见下节）；其它值直接返回可读错误。

## 模型引擎（可选，外部 runner）

不把 onnxruntime 塞进安装包：Rust 只解码音频、传路径、解析 JSON，推理在外部进程里跑。

- 配置：`D:\Apps\bpmkeytools\data\model-engine.json`（`BPM_MODEL_CONFIG` 可覆盖；数据根可用 `BPM_DATA_DIR` 覆盖）。旧版 `%APPDATA%\BPM Key Tools\model-engine.json` 在新位置缺失时首次读取会自动复制过来。字段 `exe` / `args`（`{audio}`、`{config}` 占位符）/ `timeoutSec` / `modelsDir`。
- 状态：`app_info` 的 `model` 引擎按配置返回 `ready`；`modelsDir` 里没有 `.onnx` 时判未就绪，界面标灰并在面板下方给出原因。
- 契约：runner 往 stdout 打一行 JSON（`bpm` / `bpmConfidence` / `key` / `keyConfidence` / `keyTop2` / `model` / `notes`），置信不足给 `null`。
- 参考 runner：`engine/model_runner.py`（numpy 自算 log-mel + onnxruntime），权重与许可证留在使用者侧；`engine/README.md` 有 spec 说明与权重许可提示。
- 现状：链路与解析已有用例覆盖，**真实权重尚未落盘**（网络代理不通），所以「模型 vs DSP」对比还下不了结论。


**BPM**
1. 解码：symphonia → 单声道混音 → 整数倍抽取到 11,025 Hz。
2. 起音包络：短时能量（hop ≈ rate/120，窗 3×hop）→ 半波整流差分 → 1.5 s 滑动去趋势 → 按峰值归一。
3. 稳态守卫（两道）：
   - 归一化前先算包络标准差，`< 1e-4` 直接返回空包络（纯音、持续长音、稳态噪声不会给出 BPM）。
   - 包络先做 ~75 ms 低通，再量中段 80% 的**偏度**；偏度 `< 0.80` 判为持续 / 拍频素材并记 undetermined。这一道是补 4 s 稳态大三和弦被报 156.5 BPM（置信 0.82）的假阳性：三个正弦的拍频会凑出低周期，但包络是近乎正弦的起伏、没有起音尖峰（该和弦偏度 0.29，真实律动 1.2–2.5）。
4. 自相关：先减去包络均值再算相关系数，避免「平稳信号在所有 lag 上 r≈1」的假阳性。
5. 选峰：谐波叠加 `r[lag] + 0.5·r[2lag] + 0.33·r[3lag]`，70–185 BPM 区间先验权重 1.0（刻意不做 120 BPM 尖峰），峰值 `< 0.30` 判 undetermined；另外要求峰值 ≥ 区间中位数的 2 倍（避免「所有 lag 都高」的伪周期），最后用抛物线插值到 0.1 BPM。

**调性**
1. 取若干分析窗做 FFT，按 3 个调音候选（A4 = 440 Hz，±0 / −40 / −50 音分）把谱峰落到 12 个音级，音分距离按高斯加权。
2. 12 音级 chroma 归一后，与「大调 / 小调 12 音级权重表」做余弦相似度（权重按相对主音的音级索引，旋转到绝对音级）。
3. top-1 / top-2 输出；音级聚集度 `< 0.07` 判 undetermined。
4. 置信度 = `(c1 − c2) / c1 × sqrt(聚集度)`，clamp 到 0–1；直白说：真实素材上这个值普遍偏低，界面就是靠它提示「必须人工复核」。

**真实素材实测（2026-11-17，`E:/Ai音乐设定集-Work` 抽样）**

| 素材 | 条数 | 结果 |
| --- | --- | --- |
| 律动 / loop | 8 | 5 条出 BPM（90.1–159.8），3 条 undetermined（峰值 0.06–0.24） |
| 铺底配乐（嫉妒 / 阴影 / 解谜等） | 12 | BPM 全 undetermined（峰值 0.10–0.29），调性给候选但置信 0–3% |
| 纯音（WAV/AIFF/FLAC/MP3/M4A） | 5 | BPM 全 undetermined，单条 51–144 ms |
| 稳态大三和弦（4 s，C4/E4/G4） | 1 | BPM undetermined（偏度守卫），调性 C major |

结论：明确律动素材可用，无拍点素材拒绝给数是设计意图；调性权重表区分力不足，是 40 条标注集要解决的第一件事。

## 构建

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build.ps1
```

脚本会设置 `RUSTUP_HOME` / `CARGO_HOME` 指向本机便携工具链（`D:/Ai-Files/Tools/BuildEnv/sfx-tools-rust`），再执行 `npx tauri build --no-bundle`。

产物：`src-tauri/target/release/bpm-key-tool.exe`（单文件，无旁置 DLL）。

## 测试

```powershell
$env:PATH = "D:/Ai-Files/Tools/BuildEnv/sfx-tools-rust/cargo/bin;" + $env:PATH
$env:RUSTUP_HOME = "D:/Ai-Files/Tools/BuildEnv/sfx-tools-rust/rustup"
$env:CARGO_HOME = "D:/Ai-Files/Tools/BuildEnv/sfx-tools-rust/cargo"

# 单元测试（扫描/写回往返、波形峰值、算法：合成 click / C 大三和弦 / 纯音 / 白噪声）
cargo test --offline

# 真实格式冒烟（手动，样本目录里放 WAV/AIFF/FLAC/MP3/M4A）
$env:BPM_WAVE_SAMPLE_DIR = "<音频样本目录>"
cargo test --offline analyze_real_files -- --ignored --nocapture
cargo test --offline waveform_real_files -- --ignored --nocapture

# 真实素材评测（读 eval/real-manifest.json，写 eval/results/report-real.md）
cargo test --offline eval_real_manifest -- --ignored --nocapture
```

当前基线：`9 passed / 0 failed / 3 ignored`（ignored 为两个真实样本冒烟用例 + 评测 harness）。

## 运行数据（0.4.2 起）

统一放在 `D:\Apps\bpmkeytools\data\`（可用 `BPM_DATA_DIR` 覆盖），与软件安装目录规范一致：

| 路径 | 用途 |
| --- | --- |
| `D:\Apps\bpmkeytools\data\model-engine.json` | 模型引擎配置（旧 `%APPDATA%\BPM Key Tools\model-engine.json` 首次读取时自动复制接管） |
| `D:\Apps\bpmkeytools\data\models\` | 可选：模型权重与 `spec.json`，由配置里的 `modelsDir` 指向 |
| `D:\Apps\bpmkeytools\data\webview\EBWebView\` | WebView2 用户数据（窗口在代码里用 `WebviewWindowBuilder::data_directory` 指定；旧 `%LOCALAPPDATA%\local.bpmkeytool.desktop\EBWebView` 首次启动自动复制接管） |

旧位置的文件保留不删，确认新版正常后可手动清理。界面本身不存业务数据（分析结果只在内存里，写回只改音频标签）。

## 安装与运行

- 已安装位置：`D:/Ai-Files/Tools/Exe/09-BPM Key Tools（BPM 调性识别）/bpm-key-tool-v0.4.2/`
- 带文件夹启动：`bpm-key-tool.exe "D:/某音频目录"` —— 第一个存在的目录参数会被自动扫描（脚本化、排障时省掉文件对话框）
- 命令行批量（无界面）：`cli/target/release/bpmkey-cli.exe "<目录>" "<输出.csv>"`，可加 `--jsonl` / `--quiet`；构建与列说明见 `cli/README.md`
- 桌面快捷方式：`BPM Key Tools.lnk`
- 运行依赖系统 WebView2（Windows 10/11 通常自带）

## 运行评测

```bash
python eval/evaluate.py --out eval/results
```

实测环境：Python 3.12.10 / numpy 2.3.4。不安装 scipy／librosa／aubio／essentia／torch／soundfile，不下载任何模型权重。

产物：`eval/results/results.json`（逐条）、`summary.json`（汇总）、`report.md`（可复现报告）。

## 边界

- 只有「确认并写入」会改原文件（写 TBPM/TKEY）；「标记无法确定」「跳过」不触碰文件。
- 未复核不得触发对外写入。
- 波形解码失败只影响波形显示，不影响扫描、试听与写回；OGG / Opus 暂不支持波形（symphonia 未启用对应容器）。
- aubio（GPL）与 essentia（AGPL）排除；引入 ONNX 模型前须另行审再分发许可。
- 评测指标只对合成集成立，**不代表真实曲库准确率**；详见 `eval/results/report.md`「效度声明」。

## 对应库内入口

- 项目：`D:/1-个人知识库_Vault/5-领域-A/06-软件制作/88-BPM调性识别工具/`
- 唯一状态入口：该项目 `Documentation.md`
- 方案与评测设计：该项目 `01-独立工具方案.md`、`02-评测阶段设计.md`
