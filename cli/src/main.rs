//! BPM Key Tools · 无界面批量分析器（CLI）
//!
//! 与 GUI 共用同一份算法内核：本文件不做算法实现，只通过 `#[path]` 直接挂
//! `src-tauri/src/analysis.rs`，因此任何算法改动都会自动同步到 CLI，不存在副本漂移。
//!
//! 用法：
//!   bpmkey-cli <音频目录> <输出.csv> [--jsonl <输出.jsonl>] [--quiet]
//!   bpmkey-cli --apply-tags <映射.csv> [--dry-run] [--quiet]
//!
//! 输出列：目录,文件名,BPM,BPM置信度,调性,次优调性,调性置信度,时长秒,耗时毫秒,说明

#[path = "../../src-tauri/src/analysis.rs"]
#[allow(dead_code)]
mod analysis;
mod tags;

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

/// 递归收集 wav（GUI 的「扫描文件夹」同口径只认 wav；其它格式需先在 GUI 里单独加）。
fn collect_wav(dir: &Path, out: &mut Vec<PathBuf>) {
    let rd = match std::fs::read_dir(dir) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("跳过目录 {}：{e}", dir.display());
            return;
        }
    };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_wav(&p, out);
        } else if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
            if ext.eq_ignore_ascii_case("wav") {
                out.push(p);
            }
        }
    }
}

/// CSV 字段转义：只在含分隔符/引号/换行时加引号。
fn cell(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') || s.contains('\r') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// `--apply-tags`：按映射 CSV 批量写 TBPM / TKEY。
///
/// CSV 表头认这些别名（大小写不敏感）：路径 / path / 文件路径；BPM / bpm；调性 / key / TKEY。
/// 单元格留空＝该项不写（不是清空已有标签）。
fn run_apply_tags(csv_path: &Path, dry_run: bool, quiet: bool) {
    let raw = match std::fs::read_to_string(csv_path) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("读不到映射 CSV {}：{e}", csv_path.display());
            std::process::exit(3);
        }
    };
    let raw = raw.trim_start_matches('\u{feff}');
    let mut rows = tags::parse_csv(raw);
    if rows.is_empty() {
        eprintln!("映射 CSV 是空的：{}", csv_path.display());
        std::process::exit(3);
    }
    let header: Vec<String> = rows.remove(0).iter().map(|h| h.trim().to_lowercase()).collect();
    let find = |names: &[&str]| header.iter().position(|h| names.iter().any(|n| h == n));
    let path_idx = find(&["路径", "path", "文件路径", "文件"]);
    let bpm_idx = find(&["bpm", "可写bpm", "bpm可用", "bpm实测"]);
    let key_idx = find(&["调性", "key", "tkey", "可写调性", "key可用"]);
    let Some(path_idx) = path_idx else {
        eprintln!("映射 CSV 表头缺少路径列（路径 / path）");
        std::process::exit(3);
    };

    let (mut ok, mut bpm_n, mut key_n, mut skipped, mut failed) = (0usize, 0usize, 0usize, 0usize, 0usize);
    for row in &rows {
        let path = row.get(path_idx).map(|s| s.trim()).unwrap_or("");
        if path.is_empty() {
            skipped += 1;
            continue;
        }
        let bpm = bpm_idx.and_then(|i| row.get(i)).map(|s| s.trim()).unwrap_or("");
        let key = key_idx.and_then(|i| row.get(i)).map(|s| s.trim()).unwrap_or("");
        if bpm.is_empty() && key.is_empty() {
            skipped += 1;
            continue;
        }
        match tags::apply_one(path, bpm, key, dry_run) {
            Ok(r) => {
                ok += 1;
                if r.bpm_written.is_some() {
                    bpm_n += 1;
                }
                if r.key_written.is_some() {
                    key_n += 1;
                }
                if !quiet {
                    let name = Path::new(&r.path)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or(path);
                    eprintln!(
                        "{} {} | BPM {} → {} | 调性 {} → {}",
                        if dry_run { "[dry]" } else { "[写]" },
                        name,
                        r.bpm_before.as_deref().unwrap_or("—"),
                        r.bpm_written.as_deref().unwrap_or("（不动）"),
                        r.key_before.as_deref().unwrap_or("—"),
                        r.key_written.as_deref().unwrap_or("（不动）")
                    );
                }
            }
            Err(e) => {
                failed += 1;
                eprintln!("失败 {}：{e}", path);
            }
        }
    }
    eprintln!(
        "{}：成功 {}（写 BPM {}、写调性 {}）、跳过 {}、失败 {}、共 {} 行",
        if dry_run { "试运行（未写入任何文件）" } else { "写标签完成" },
        ok,
        bpm_n,
        key_n,
        skipped,
        failed,
        rows.len()
    );
    if failed > 0 {
        std::process::exit(1);
    }
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut jsonl_path: Option<PathBuf> = None;
    let mut apply_tags: Option<PathBuf> = None;
    let mut dry_run = false;
    let mut quiet = false;
    let mut positional: Vec<String> = Vec::new();

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--jsonl" => {
                if i + 1 < args.len() {
                    jsonl_path = Some(PathBuf::from(&args[i + 1]));
                    i += 1;
                }
            }
            "--apply-tags" => {
                if i + 1 < args.len() {
                    apply_tags = Some(PathBuf::from(&args[i + 1]));
                    i += 1;
                }
            }
            "--dry-run" => dry_run = true,
            "--quiet" | "-q" => quiet = true,
            "-h" | "--help" => {
                println!("用法：bpmkey-cli <音频目录> <输出.csv> [--jsonl <输出.jsonl>] [--quiet]");
                println!("      bpmkey-cli --apply-tags <映射.csv> [--dry-run] [--quiet]");
                return;
            }
            other => positional.push(other.to_string()),
        }
        i += 1;
    }

    if let Some(map) = apply_tags {
        run_apply_tags(&map, dry_run, quiet);
        return;
    }

    if positional.len() < 2 {
        eprintln!("用法：bpmkey-cli <音频目录> <输出.csv> [--jsonl <输出.jsonl>] [--quiet]");
        std::process::exit(2);
    }
    args.clear();

    let root = PathBuf::from(&positional[0]);
    let out_path = PathBuf::from(&positional[1]);
    if let Some(parent) = out_path.parent() {
        std::fs::create_dir_all(parent).ok();
    }

    let mut files = Vec::new();
    collect_wav(&root, &mut files);
    files.sort();
    if !quiet {
        eprintln!("共找到 {} 个 wav", files.len());
    }

    let csv_file = File::create(&out_path).expect("创建 CSV 失败");
    let mut csv = BufWriter::new(csv_file);
    csv.write_all(&[0xEF, 0xBB, 0xBF]).ok(); // UTF-8 BOM：Excel 打开中文不乱码
    writeln!(
        csv,
        "目录,文件名,BPM,BPM置信度,调性,次优调性,调性置信度,时长秒,耗时毫秒,说明"
    )
    .unwrap();

    let mut jsonl = jsonl_path.map(|p| {
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent).ok();
        }
        BufWriter::new(File::create(&p).expect("创建 JSONL 失败"))
    });

    let (mut ok, mut bpm_hit, mut key_hit, mut err) = (0usize, 0usize, 0usize, 0usize);
    for (idx, p) in files.iter().enumerate() {
        let dir_name = p
            .parent()
            .and_then(|d| d.file_name())
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        let file_name = p
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();

        match analysis::analyze_file(p, "dsp") {
            Ok(r) => {
                ok += 1;
                if r.bpm.is_some() {
                    bpm_hit += 1;
                }
                if r.key.is_some() {
                    key_hit += 1;
                }
                let bpm = r.bpm.map(|v| format!("{v:.1}")).unwrap_or_default();
                let key = r.key.clone().unwrap_or_default();
                let key2 = r.key_top2.clone().unwrap_or_default();
                writeln!(
                    csv,
                    "{},{},{},{:.3},{},{},{:.3},{:.2},{},{}",
                    cell(&dir_name),
                    cell(&file_name),
                    bpm,
                    r.bpm_confidence,
                    cell(&key),
                    cell(&key2),
                    r.key_confidence,
                    r.duration_sec,
                    r.elapsed_ms,
                    cell(&r.notes.join(" / "))
                )
                .unwrap();
                if let Some(j) = jsonl.as_mut() {
                    writeln!(j, "{}", serde_json::to_string(&r).unwrap()).unwrap();
                }
                if !quiet {
                    eprintln!(
                        "[{}/{}] {} | BPM {} | {} ({:.2})",
                        idx + 1,
                        files.len(),
                        file_name,
                        if bpm.is_empty() { "—".to_string() } else { bpm },
                        if key.is_empty() { "—".to_string() } else { key },
                        r.key_confidence
                    );
                }
            }
            Err(e) => {
                err += 1;
                writeln!(csv, "{},{},,,,,,,,{}", cell(&dir_name), cell(&file_name), cell(&e)).unwrap();
                if !quiet {
                    eprintln!("[{}/{}] {} | 失败：{e}", idx + 1, files.len(), file_name);
                }
            }
        }
        csv.flush().ok();
    }
    csv.flush().ok();
    if let Some(j) = jsonl.as_mut() {
        j.flush().ok();
    }

    eprintln!(
        "完成：成功 {ok}（出 BPM {bpm_hit}、出调性 {key_hit}）、失败 {err}、共 {} 条；CSV → {}",
        files.len(),
        out_path.display()
    );
}
