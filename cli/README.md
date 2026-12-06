# bpmkey-cli · 无界面批量分析器

GUI 之外的批量入口：扫一个目录，把每个 wav 的 BPM / 调性 / 置信度导成 CSV（可另出 JSONL）。

## 为什么不复制算法

`src/main.rs` 用 `#[path = "../../src-tauri/src/analysis.rs"]` 直接挂 GUI 的算法内核，**没有任何算法副本**。
改 `analysis.rs` 会同时改到 GUI 和 CLI，不会出现两边结果不一致。

本 crate 与 `src-tauri` 相互独立，不参与 `npx tauri build`，不影响产品打包与发布流程。

## 用法

```powershell
cd D:\Ai-Files\Repos\bpm-key-tools\cli
cargo build --release --offline
.\target\release\bpmkey-cli.exe "E:\MX-现代-My" "D:\out\analysis.csv"
```

可选参数：

| 参数 | 作用 |
| --- | --- |
| `--jsonl <路径>` | 额外输出逐条 JSON（字段同 `AnalysisResult`，含 notes） |
| `--quiet` / `-q` | 不打印逐条进度，只出结束汇总 |

## 写标签：`--apply-tags`

```powershell
bpmkey-cli --apply-tags "映射.csv" --dry-run   # 先看会改什么，不落盘
bpmkey-cli --apply-tags "映射.csv"
```

映射 CSV 表头认这些别名（大小写不敏感）：

| 列 | 可用表头 | 说明 |
| --- | --- | --- |
| 路径 | `路径` / `path` / `文件路径` | 绝对路径 |
| BPM | `BPM` / `bpm` | 空＝这一项不写；小数按四舍五入取整（ID3v2 的 TBPM 只收整数） |
| 调性 | `调性` / `key` / `TKEY` | 空＝这一项不写，例如 `D minor`、`Bb major` |

语义与 GUI 的「写回元数据」一致：只写 ID3v2 的 TBPM / TKEY，主标签不存在时新建，其余标签与音频数据原样保留；**空值不擦除已有标签**。

## 输出列

`目录, 文件名, BPM, BPM置信度, 调性, 次优调性, 调性置信度, 时长秒, 耗时毫秒, 说明`

- BPM 为空＝算法判 undetermined（无拍点素材按设计拒绝给数，不是失败）。
- 调性置信度普遍很低，是算法已知短板，写标签前必须人工复核。

## 只扫 wav

扫描只收 `.wav`；mp3/m4a/flac 等请在 GUI 里单条添加，或先用 ffmpeg 转 wav。

## 已知边界

- **八度歧义**：BPM 可能给出真值的 2 倍或 3 倍（实测 YuE2 曲库里 29 条有真值的素材，只有 10% 落在 ±2 BPM 内）。批量落库前必须用台账/生成器自带的 TBPM 锚定，别直接信检测值。
- BPM 输出保留 0.1，但 ID3v2 的 TBPM 只接受整数，写标签时取整。
- **非法 RIFF INFO 键**：部分 YuE2 输出的 INFO 里有 `PAD `（尾随空格）项，lofty 会整文件读取失败（GUI 同样受影响）。这是上游文件问题，可在写标签前把该键改成 `PADD`（零长度填充项，不动音频）。
