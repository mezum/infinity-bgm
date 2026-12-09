//! infinity-bgm CLI。サブコマンドは今後 generate / play / gui などを追加する前提。

use infinity_bgm::{Score, render};
use std::io::Write;
use std::process::ExitCode;
use std::time::Instant;

const USAGE: &str = "使い方:
  infinity-bgm render <score.yaml> -o <out.wav> [--bits 16|24]
  infinity-bgm generate [--genre house|trance|edm|eurobeat|chiptune] [--seed N] [--bpm N] [--title T] [-o song.yaml] [--stats]";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("render") => cmd_render(&args[1..]),
        Some("generate") => cmd_generate(&args[1..]),
        _ => Err(USAGE.to_string()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("エラー: {e}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_render(args: &[String]) -> Result<(), String> {
    let (mut input, mut output, mut bits) = (None, None, 16u16);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "-o" | "--output" => output = it.next().cloned(),
            "--bits" => {
                bits = it
                    .next()
                    .and_then(|b| b.parse().ok())
                    .filter(|b| *b == 16 || *b == 24)
                    .ok_or("--bits は 16 か 24")?
            }
            _ if input.is_none() => input = Some(a.clone()),
            _ => return Err(format!("不明な引数 '{a}'\n{USAGE}")),
        }
    }
    let (Some(input), Some(output)) = (input, output) else {
        return Err(USAGE.to_string());
    };
    let text = std::fs::read_to_string(&input).map_err(|e| format!("{input}: {e}"))?;
    let score = Score::from_yaml(&text).map_err(|e| format!("{input}: {e}"))?;

    let t0 = Instant::now();
    let r = render(&score).map_err(|e| format!("{input}: {e}"))?;
    let elapsed = t0.elapsed();

    write_wav(&output, &r.pcm, r.meta.sample_rate, bits).map_err(|e| format!("{output}: {e}"))?;

    let frames = r.pcm.len() / 2;
    let peak = r.pcm.iter().fold(0f32, |m, x| m.max(x.abs()));
    let rms =
        (r.pcm.iter().map(|x| (*x as f64).powi(2)).sum::<f64>() / r.pcm.len().max(1) as f64).sqrt();
    let nan = r.pcm.iter().filter(|x| !x.is_finite()).count();
    let secs = frames as f64 / r.meta.sample_rate as f64;
    println!(
        "{} ({} 小節, {:.2} 秒, {} フレーム) -> {output} ({bits}bit)",
        score.title, score.bars, secs, frames
    );
    println!(
        "レンダリング {:.2} 秒 (実時間比 x{:.1})",
        elapsed.as_secs_f64(),
        secs / elapsed.as_secs_f64()
    );
    println!(
        "peak {:.3} ({:.1} dBFS), rms {:.1} dBFS, NaN/Inf {}",
        peak,
        20.0 * peak.log10(),
        20.0 * rms.log10(),
        nan
    );
    for s in &r.meta.sections {
        println!(
            "  {:?} {} 小節目〜 ({} 小節) @ {:.2} 秒",
            s.kind,
            s.bar,
            s.bars,
            s.start as f64 / r.meta.sample_rate as f64
        );
    }
    Ok(())
}

/// PCM (インターリーブ ステレオ f32) を 16/24bit WAV で書き出す
fn write_wav(path: &str, pcm: &[f32], sr: u32, bits: u16) -> std::io::Result<()> {
    let bytes = bits as u32 / 8;
    let data_len = pcm.len() as u32 * bytes;
    let mut w = std::io::BufWriter::new(std::fs::File::create(path)?);
    w.write_all(b"RIFF")?;
    w.write_all(&(36 + data_len).to_le_bytes())?;
    w.write_all(b"WAVEfmt ")?;
    w.write_all(&16u32.to_le_bytes())?;
    w.write_all(&1u16.to_le_bytes())?; // PCM
    w.write_all(&2u16.to_le_bytes())?; // ステレオ
    w.write_all(&sr.to_le_bytes())?;
    w.write_all(&(sr * 2 * bytes).to_le_bytes())?;
    w.write_all(&(2 * bytes as u16).to_le_bytes())?;
    w.write_all(&bits.to_le_bytes())?;
    w.write_all(b"data")?;
    w.write_all(&data_len.to_le_bytes())?;
    let max = ((1i32 << (bits - 1)) - 1) as f32;
    for &x in pcm {
        let v = (x.clamp(-1.0, 1.0) * max).round() as i32;
        w.write_all(&v.to_le_bytes()[..bytes as usize])?;
    }
    w.flush()
}

/// 作曲して譜面 (YAML) を書き出す。-o を省略すると標準出力へ。--stats でメロディの品質指標を表示する
fn cmd_generate(args: &[String]) -> Result<(), String> {
    use infinity_bgm::compose::{self, GENRES, Options};
    let (mut genre, mut seed, mut output, mut stats) = (None, None, None, false);
    let mut opts = Options::default();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().cloned().ok_or(format!("{a} に値がありません"));
        match a.as_str() {
            "--genre" => genre = Some(val()?.parse()?),
            "--seed" => seed = Some(val()?.parse::<u64>().map_err(|e| format!("--seed: {e}"))?),
            "--bpm" => opts.bpm = Some(val()?.parse::<f64>().map_err(|e| format!("--bpm: {e}"))?),
            "--title" => opts.title = Some(val()?),
            "-o" | "--output" => output = Some(val()?),
            "--stats" => stats = true,
            _ => return Err(format!("不明な引数 '{a}'\n{USAGE}")),
        }
    }
    // 省略時は時刻から決める (表示するので同じ曲を再生成できる)
    let seed = seed.unwrap_or_else(|| {
        let t = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default();
        t.as_nanos() as u64 % 1_000_000_000
    });
    let genre = genre.unwrap_or(GENRES[(seed % GENRES.len() as u64) as usize]);
    let score = compose::generate(genre, seed, &opts);
    let yaml = score.to_yaml()?;
    match &output {
        Some(o) => std::fs::write(o, &yaml).map_err(|e| format!("{o}: {e}"))?,
        None => print!("{yaml}"),
    }
    let secs = score.bars as f64 * 240.0 / score.tempo[0].bpm;
    eprintln!(
        "{} ({:?}, seed {seed}, {} BPM, {} {:?}, {} 小節, {}:{:02})",
        score.title,
        genre,
        score.tempo[0].bpm,
        score.key[0].root,
        score.key[0].scale,
        score.bars,
        secs as u32 / 60,
        secs as u32 % 60
    );
    if stats {
        eprintln!("{}", compose::analyze(&score));
    }
    Ok(())
}
