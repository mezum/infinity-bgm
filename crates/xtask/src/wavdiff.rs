//! `cargo xtask wavdiff A.wav B.wav`: 2 つの WAV の差 (B − A) の信号の大きさ (docs/node_graph.md 10.3 の N7)。
//! 出すもの: 差のピークと RMS (dBFS)、ピークの位置、差が 0 でない最初と最後の位置 (秒)。
//! 読めるのは整数の PCM (16・24 bit。`render --bits` の書き出し)。チャンネルは全部を 1 列に並べて比べる (位置はフレームで数える)。

use std::path::Path;

pub fn main(args: &[String]) -> Result<(), String> {
    let [a, b] = args else {
        return Err("使い方: cargo xtask wavdiff A.wav B.wav".into());
    };
    let (sr, ch, x) = read(Path::new(a))?;
    let (sr2, ch2, y) = read(Path::new(b))?;
    if (sr, ch) != (sr2, ch2) {
        return Err(format!(
            "形式が違います ({sr} Hz {ch} ch と {sr2} Hz {ch2} ch)"
        ));
    }
    let sec = |i: usize| (i / ch) as f64 / sr as f64;
    let n = x.len().max(y.len());
    let (mut peak, mut at, mut sum) = (0.0f64, 0, 0.0f64);
    let (mut first, mut last) = (None, 0);
    for i in 0..n {
        let d = y.get(i).copied().unwrap_or(0.0) - x.get(i).copied().unwrap_or(0.0);
        if d != 0.0 {
            first.get_or_insert(i);
            last = i;
        }
        sum += d * d;
        if d.abs() > peak {
            (peak, at) = (d.abs(), i);
        }
    }
    let db = |v: f64| {
        if v > 0.0 {
            format!("{:.1} dBFS", 20.0 * v.log10())
        } else {
            "-inf".into()
        }
    };
    let rms = (sum / n.max(1) as f64).sqrt();
    match first {
        None => println!("一致 ({:.2} 秒)", sec(n)),
        Some(f) => println!(
            "ピーク {} ({:.3} 秒)  RMS {}  差のある区間 {:.3}〜{:.3} 秒 (全体 {:.2} 秒){}",
            db(peak),
            sec(at),
            db(rms),
            sec(f),
            sec(last),
            sec(n),
            if x.len() != y.len() {
                "  長さが違う"
            } else {
                ""
            }
        ),
    }
    Ok(())
}

/// (サンプルレート, チャンネル数, インターリーブの値 (±1))
fn read(p: &Path) -> Result<(u32, usize, Vec<f64>), String> {
    let b = std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))?;
    let bad = || format!("{}: WAV として読めません", p.display());
    if b.len() < 12 || &b[0..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return Err(bad());
    }
    let u16_at = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]);
    let u32_at = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
    let (mut fmt, mut i) = (None, 12);
    while i + 8 <= b.len() {
        let (id, len) = (&b[i..i + 4], u32_at(i + 4) as usize);
        let body = i + 8;
        if id == b"fmt " {
            // (形式 1 = 整数, チャンネル数, レート, ビット数)
            fmt = Some((
                u16_at(body),
                u16_at(body + 2),
                u32_at(body + 4),
                u16_at(body + 14),
            ));
        } else if id == b"data" {
            let (tag, ch, sr, bits) = fmt.ok_or_else(bad)?;
            if tag != 1 || !(bits == 16 || bits == 24) {
                return Err(format!("{}: 整数の 16・24 bit だけ読めます", p.display()));
            }
            let data = &b[body..(body + len).min(b.len())];
            let v = data
                .chunks_exact(bits as usize / 8)
                .map(|s| match s {
                    [a, b] => i16::from_le_bytes([*a, *b]) as f64 / 32768.0,
                    [a, b, c] => (i32::from_le_bytes([0, *a, *b, *c]) >> 8) as f64 / 8_388_608.0,
                    _ => unreachable!(),
                })
                .collect();
            return Ok((sr, ch as usize, v));
        }
        i = body + len + (len & 1);
    }
    Err(bad())
}
