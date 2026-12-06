//! 标签写回：把分析结果落到文件的 ID3v2（TBPM / TKEY）。
//!
//! 语义与 GUI 的 `write_metadata`（`src-tauri/src/main.rs`）一致：
//! - 只写 ID3v2，主标签不存在时新建，其余标签与音频数据原样保留；
//! - TBPM 只接受整数，小数按四舍五入落盘；
//! - 空字符串表示「这一项不写」，不是「清空」。
//!
//! 为什么 CLI 也做这件事：GUI 只能一条条点，整库回填需要批量入口；两边的落点
//! 必须相同，否则同一个文件在 GUI 和 CLI 下会得到不同的标签。

use lofty::config::{ParseOptions, WriteOptions};
use lofty::file::BoundTaggedFile;
use lofty::prelude::*;
use lofty::tag::{Tag, TagType};
use std::path::Path;

/// 单条写回结果。
pub struct Applied {
    pub path: String,
    pub bpm_before: Option<String>,
    pub key_before: Option<String>,
    pub bpm_written: Option<String>,
    pub key_written: Option<String>,
}

/// 把 BPM（可空）与调性（可空）写入 `path`。`dry_run` 只读不写。
pub fn apply_one(path: &str, bpm: &str, key: &str, dry_run: bool) -> Result<Applied, String> {
    let p = Path::new(path);
    if !p.is_file() {
        return Err(format!("文件不存在：{path}"));
    }
    let bpm_trim = bpm.trim();
    let key_trim = key.trim();
    if bpm_trim.is_empty() && key_trim.is_empty() {
        return Err("BPM 与调性均为空，没有可写入的值".into());
    }

    let handle = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(p)
        .map_err(|e| format!("打开文件失败（可能被其他程序占用）：{e}"))?;
    let mut bound = BoundTaggedFile::read_from(handle, ParseOptions::new())
        .map_err(|e| format!("读取失败：{e}"))?;

    let bpm_before = bound
        .primary_tag()
        .and_then(|tag| {
            tag.get_string(&ItemKey::IntegerBpm)
                .or_else(|| tag.get_string(&ItemKey::Bpm))
        })
        .map(str::to_owned);
    let key_before = bound
        .primary_tag()
        .and_then(|tag| tag.get_string(&ItemKey::InitialKey))
        .map(str::to_owned);

    let result = Applied {
        path: path.to_string(),
        bpm_before,
        key_before,
        bpm_written: (!bpm_trim.is_empty()).then(|| bpm_trim.to_owned()),
        key_written: (!key_trim.is_empty()).then(|| key_trim.to_owned()),
    };
    if dry_run {
        return Ok(result);
    }

    {
        let tag = match bound.primary_tag_mut() {
            Some(tag) => tag,
            None => {
                bound.insert_tag(Tag::new(TagType::Id3v2));
                bound
                    .primary_tag_mut()
                    .expect("insert_tag 后主标签必然存在")
            }
        };
        if !bpm_trim.is_empty() {
            // ID3v2 的 TBPM 只接受整数；小数会被丢弃，因此统一取整写入。
            let bpm_text = if bpm_trim.parse::<u32>().is_ok() {
                bpm_trim.to_owned()
            } else if let Ok(float_val) = bpm_trim.parse::<f64>() {
                format!("{}", float_val.round() as u32)
            } else {
                return Err(format!("BPM 既不是整数也不是数值：{bpm_trim}"));
            };
            tag.insert_text(ItemKey::IntegerBpm, bpm_text);
        }
        if !key_trim.is_empty() {
            tag.insert_text(ItemKey::InitialKey, key_trim.to_owned());
        }
    }
    bound
        .save(WriteOptions::default())
        .map_err(|e| format!("写回失败（文件未改动或部分改动）：{e}"))?;
    Ok(result)
}

/// 极简 CSV 解析：支持双引号包裹、`""` 转义、CRLF；返回每行字段。
pub fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            match c {
                '"' => {
                    if chars.peek() == Some(&'"') {
                        chars.next();
                        field.push('"');
                    } else {
                        quoted = false;
                    }
                }
                _ => field.push(c),
            }
        } else {
            match c {
                '"' if field.is_empty() => quoted = true,
                ',' => {
                    row.push(std::mem::take(&mut field));
                }
                '\n' => {
                    row.push(std::mem::take(&mut field));
                    if !row.iter().all(|f| f.trim().is_empty()) {
                        rows.push(std::mem::take(&mut row));
                    } else {
                        row.clear();
                    }
                }
                '\r' => {}
                _ => field.push(c),
            }
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        if !row.iter().all(|f| f.trim().is_empty()) {
            rows.push(row);
        }
    }
    rows
}
