//! infinity-bgm CLI。サブコマンドは今後 generate / play / gui などを追加する前提。

use infinity_bgm::dj::{self, Dj, Song, TransitionKind};
use infinity_bgm::engine::{self, Config, Engine, Status, Supplier};
use infinity_bgm::{Score, render};
use std::io::Write;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Instant;

const USAGE: &str = "使い方:
  infinity-bgm [gui] [score.yaml...] [--device 名|null] [--volume 0〜1] [--transition 種類|auto] [--no-viz] [--quit-after 秒] [--size 幅x高さ] [--skip-after 秒] [--scrub-after 秒]   (GUI)
  infinity-bgm render <score.yaml> -o <out.wav> [--bits 16|24]
  infinity-bgm play [score.yaml...] [--genre house,trance,...] [--device 名|null] [--list-devices] [--transition 種類|auto]
                    [--save-dir DIR] [--volume 0〜1] [--stop-after トランジション数] [--seed N] [--skip-every 秒]
  infinity-bgm mix <a.yaml> <b.yaml> -o <out.wav> [--transition 種類|all] [--excerpt 秒] [--seed N] [--loop-bars 1|2|4]
  infinity-bgm generate [--genre house|trance|edm|eurobeat|chiptune] [--seed N] [--bpm N] [--title T] [--after prev.yaml] [-o song.yaml] [--stats]

トランジションの種類: cut, long_mix, filter_sweep, echo_out, reverb_out, scratch, roll";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("render") => cmd_render(&args[1..]),
        Some("mix") => cmd_mix(&args[1..]),
        Some("play") => cmd_play(&args[1..]),
        Some("generate") => cmd_generate(&args[1..]),
        Some("gui") => infinity_bgm::ui::run(&args[1..]),
        None => infinity_bgm::ui::run(&args),
        Some(a) if a.starts_with("--") => infinity_bgm::ui::run(&args),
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

fn load(path: &str) -> Result<Score, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    Score::from_yaml(&text).map_err(|e| format!("{path}: {e}"))
}

/// ヘッドレスの無限再生。譜面ファイルがあれば巡回し、無ければ作曲し続ける
fn cmd_play(args: &[String]) -> Result<(), String> {
    let (mut files, mut genres, mut cfg, mut stop_after, mut skip_every) =
        (vec![], vec![], Config::default(), None, None);
    cfg.seed = engine::time_seed(); // --seed で上書きできる
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().cloned().ok_or(format!("{a} の値がありません"));
        match a.as_str() {
            "--list-devices" => {
                for d in engine::list_devices()? {
                    println!("{d}");
                }
                return Ok(());
            }
            "--device" => cfg.device = Some(val()?),
            "--transition" => {
                let v = val()?;
                cfg.transition = match v.as_str() {
                    "auto" => None,
                    _ => Some(
                        TransitionKind::parse(&v).ok_or(format!("不明なトランジション '{v}'"))?,
                    ),
                }
            }
            "--save-dir" => cfg.save_dir = Some(val()?.into()),
            "--volume" => cfg.volume = val()?.parse().map_err(|e| format!("--volume: {e}"))?,
            "--stop-after" => {
                stop_after = Some(
                    val()?
                        .parse::<u64>()
                        .map_err(|e| format!("--stop-after: {e}"))?,
                )
            }
            "--seed" => cfg.seed = val()?.parse().map_err(|e| format!("--seed: {e}"))?,
            "--skip-every" => {
                skip_every = Some(
                    val()?
                        .parse::<f64>()
                        .map_err(|e| format!("--skip-every: {e}"))?,
                )
            }
            "--genre" => {
                for g in val()?.split(',') {
                    genres.push(g.parse::<infinity_bgm::score::Genre>()?);
                }
            }
            _ => files.push(a.clone()),
        }
    }
    for f in &files {
        load(f)?;
    }
    let save_dir = cfg
        .save_dir
        .clone()
        .unwrap_or_else(engine::default_save_dir);
    let mut i = 0;
    // 譜面ファイルの指定が無ければ作曲し続ける
    let mut compose_next = infinity_bgm::compose::endless(cfg.seed);
    let supplier: Supplier = Box::new(move |opts| {
        if files.is_empty() {
            let genres = if genres.is_empty() {
                &opts.genres
            } else {
                &genres
            };
            return Ok(compose_next(genres, opts.after.as_ref()));
        }
        let f = &files[i % files.len()];
        i += 1;
        load(f)
    });
    let engine = Engine::start(cfg, supplier)?;
    let st = engine.status();
    println!(
        "再生開始: {} ({} Hz)  譜面の保存先: {}  Ctrl+C で終了",
        st.device,
        st.sample_rate,
        save_dir.display()
    );
    let t0 = Instant::now();
    let mut last_log = Instant::now();
    let (mut seen, mut arrived) = (0, 0.0);
    let mut last_skip = Instant::now();
    loop {
        std::thread::sleep(std::time::Duration::from_millis(100));
        if skip_every.is_some_and(|s| last_skip.elapsed().as_secs_f64() >= s) {
            // 試験用: GUI のスキップボタンと同じコマンド (トランジション中は無視される)
            last_skip = Instant::now();
            engine.send(engine::Command::Skip);
            println!("[{:>7.1}s] スキップ", t0.elapsed().as_secs_f64());
        }
        let st = engine.status();
        let done = stop_after.is_some_and(|n| st.transitions >= n);
        if st.render_secs != arrived {
            arrived = st.render_secs;
            println!(
                "[{:>7.1}s] 次の曲が届いた: 作曲+レンダリング {:.1} 秒、必要になるまで残り {:.1} 秒",
                t0.elapsed().as_secs_f64(),
                st.render_secs,
                st.render_lead
            );
        }
        if st.transitions > seen
            && let Some(r) = st.last_transition
        {
            seen = st.transitions;
            println!(
                "[{:>7.1}s] トランジション #{seen}: {}{}{}{} {:.1}→{:.1} bpm",
                t0.elapsed().as_secs_f64(),
                if r.skip { "スキップ " } else { "" },
                r.label(),
                r.wanted
                    .map_or(String::new(), |w| format!(" ({w} の代わり)")),
                if r.waited {
                    " (次の曲待ちの延長)"
                } else {
                    ""
                },
                r.bpm.0,
                r.bpm.1
            );
        }
        if last_log.elapsed().as_secs_f64() >= 2.0 || done {
            last_log = Instant::now();
            println!(
                "[{:>7.1}s] {}",
                t0.elapsed().as_secs_f64(),
                status_line(&st)
            );
        }
        if done {
            break;
        }
    }
    engine.shutdown();
    Ok(())
}

/// 状態の 1 行表示
fn status_line(s: &Status) -> String {
    let db = |x: f32| 20.0 * (x + 1e-9).log10();
    let mmss = |t: f64| format!("{}:{:02}", t as u64 / 60, t as u64 % 60);
    let mut line = match &s.current {
        Some(c) => format!(
            "{} {}/{} {} 小節{} {:.0}bpm {}",
            c.title,
            mmss(c.position),
            mmss(c.length),
            c.section.as_deref().unwrap_or("-"),
            c.bar,
            c.bpm,
            c.key
        ),
        None => "(準備中)".into(),
    };
    if let Some(n) = &s.next {
        line += &format!(" | 次: {}", n.title);
    }
    if let Some((t, p)) = &s.rendering {
        line += &format!(" | レンダリング {t} {:.0}%", p * 100.0);
    }
    if s.skip_waiting {
        line += " | スキップ: 次の曲待ち";
    }
    if let Some(t) = &s.transition {
        let mut name = match t.loop_bars {
            0 => t.kind.to_string(),
            n => format!("{} {n} 小節", t.kind),
        };
        if t.skip {
            name = format!("スキップ {name}");
        }
        if let Some(w) = t.wanted {
            name += &format!(" ({w} の代わり)");
        }
        line += &match (t.active, t.waiting) {
            (true, true) => format!(" | 次の曲待ち ({} 小節ループ)", t.loop_bars),
            (true, false) => format!(" | {name} {:.0}%", t.progress * 100.0),
            _ => format!(" | {name} まで {:.1}s", t.starts_in),
        };
    }
    line += &format!(
        " | peak {:.1}/{:.1} rms {:.1}/{:.1} dB | 完了 {} | underrun {} xrun {} | cpu render {:.1}% mix {:.1}%",
        db(s.peak[0]),
        db(s.peak[1]),
        db(s.rms[0]),
        db(s.rms[1]),
        s.transitions,
        s.underruns,
        s.xruns,
        s.render_cpu * 100.0,
        s.mixer_cpu * 100.0
    );
    if let Some(e) = &s.error {
        line += &format!(" | エラー: {e}");
    }
    line
}

/// 2 曲をオフラインで繋いで WAV に書き出し、検証結果を表示する
fn cmd_mix(args: &[String]) -> Result<(), String> {
    let (mut files, mut output, mut kinds, mut excerpt, mut seed) = (vec![], None, vec![], None, 1);
    let mut loop_bars = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().cloned().ok_or(format!("{a} の値がありません"));
        match a.as_str() {
            "-o" | "--output" => output = Some(val()?),
            "--transition" => {
                let v = val()?;
                kinds = match v.as_str() {
                    "all" => TransitionKind::ALL.to_vec(),
                    "auto" => vec![],
                    _ => vec![
                        TransitionKind::parse(&v).ok_or(format!("不明なトランジション '{v}'"))?,
                    ],
                }
            }
            "--excerpt" => excerpt = Some(val()?.parse::<f64>().map_err(|e| e.to_string())?),
            "--seed" => seed = val()?.parse().map_err(|e| format!("--seed: {e}"))?,
            "--loop-bars" => {
                loop_bars = Some(val()?.parse().map_err(|e| format!("--loop-bars: {e}"))?)
            }
            _ => files.push(a.clone()),
        }
    }
    let ([fa, fb], Some(output)) = (&files[..], output) else {
        return Err(USAGE.to_string());
    };
    let (sa, sb) = (load(fa)?, load(fb)?);
    let a = Arc::new(Song::render(&sa).map_err(|e| format!("{fa}: {e}"))?);
    let b = Arc::new(Song::render(&sb).map_err(|e| format!("{fb}: {e}"))?);
    let src_click = dj::pcm_stats(&a.pcm).click.max(dj::pcm_stats(&b.pcm).click);
    println!(
        "A: {} ({:.1} 秒)  B: {} ({:.1} 秒)  元の曲のクリック指標 {src_click:.1}",
        a.title,
        a.secs(),
        b.title,
        b.secs()
    );
    let runs: Vec<Option<TransitionKind>> = if kinds.is_empty() {
        vec![None]
    } else {
        kinds.into_iter().map(Some).collect()
    };
    let multi = runs.len() > 1;
    for kind in runs {
        let mut dj = Dj::new(seed);
        dj.set_transition(kind);
        dj.loop_bars = loop_bars;
        dj.push(a.clone());
        dj.push(b.clone());
        // B のミックスアウト位置 (次の曲待ちのループが始まるところ) まで回す
        let mut pcm = vec![];
        let mut buf = [0f32; 512];
        while dj.completed() == 0 || !dj.transition_info().is_some_and(|i| i.active) {
            dj.process(&mut buf);
            pcm.extend_from_slice(&buf);
        }
        let rec = dj.last_transition().unwrap();
        let sr = infinity_bgm::SAMPLE_RATE as f64;
        let (from, to) = match excerpt {
            Some(s) => (
                rec.start.saturating_sub((s * sr) as u64),
                (rec.end + (s * sr) as u64).min(pcm.len() as u64 / 2),
            ),
            None => (0, pcm.len() as u64 / 2),
        };
        let out = &pcm[from as usize * 2..to as usize * 2];
        let path = if multi {
            output.replace(".wav", &format!("_{}.wav", rec.kind))
        } else {
            output.clone()
        };
        write_wav(&path, out, infinity_bgm::SAMPLE_RATE, 16).map_err(|e| format!("{path}: {e}"))?;
        let st = dj::pcm_stats(out);
        // クリックと無音はトランジションの前後 1 秒だけで見る
        let near = dj::pcm_stats(
            &pcm[rec.start.saturating_sub(48_000) as usize * 2
                ..((rec.end + 48_000) as usize * 2).min(pcm.len())],
        );
        let al = dj::verify_alignment(&sa, &sb, rec.kind, loop_bars)?;
        println!(
            "{:<12} {:>6.1}〜{:>6.1} 秒 (B 入り {:>6.1}, {:.1}→{:.1} bpm)  peak {:.3}  NaN {}  最長無音 {:.2} 秒  クリック {:.1}  拍ずれ最大 {:.2} ms (比べた数 {})  -> {path}",
            rec.label(),
            (rec.start - from) as f64 / sr,
            (rec.end - from) as f64 / sr,
            (rec.enter - from) as f64 / sr,
            rec.bpm.0,
            rec.bpm.1,
            st.peak,
            st.non_finite,
            near.longest_quiet,
            near.click,
            al.max_offset_ms,
            al.checked,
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
            // 前の曲の譜面に合わせる (テンポ・キー・イントロのコード)
            "--after" => {
                let f = val()?;
                let y = std::fs::read_to_string(&f).map_err(|e| format!("{f}: {e}"))?;
                let prev = infinity_bgm::Score::from_yaml(&y).map_err(|e| format!("{f}: {e}"))?;
                opts.after = Some(compose::After::of(&prev));
            }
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
