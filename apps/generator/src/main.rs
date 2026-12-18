//! infinity-bgm-cli: 作曲・描画・ヘッドレス再生などの CLI のコマンド。GUI は apps/player の infinity-bgm。

use ibgm_compose as compose;
use ibgm_core::{Score, render};
use ibgm_player::dj::{self, Dj, Song, TempoMode, TransitionKind};
use ibgm_player::engine::{self, Config, Engine, Status, Supplier};
use ibgm_player::startup::DEBUG_BUILD_WARNING;
use std::io::Write;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Instant;

const USAGE: &str = "使い方:
  infinity-bgm-cli render <score.yaml> -o <out.wav> [--bits 16|24] [--render-threads N]
  infinity-bgm-cli play [score.yaml...] [--genre piano-house,uplifting,...] [--device 名|null] [--list-devices] [--transition 種類|auto]
                        [--save-dir DIR] [--volume 0〜1] [--priority low|normal] [--render-threads N] [--stop-after トランジション数] [--seed N] [--skip-every 秒] [--mood -2〜+2|auto] [--stretch auto|off]
  infinity-bgm-cli mix <a.yaml> <b.yaml> -o <out.wav> [--transition 種類|all] [--excerpt 秒] [--seed N] [--loop-bars 1|2|4] [--stretch auto|off|倍率]
  infinity-bgm-cli bench [--songs N] [--genre a,b,...] [--seed N] [--priority low|normal] [--render-threads N] [--no-ftz] [--no-fx]
  infinity-bgm-cli generate [--genre GENRES] [--seed N] [--bpm N] [--title T] [--after prev.yaml] [--mood -2〜+2|auto] [-o song.yaml] [--stats]
  infinity-bgm-cli convert <old.yaml> -o <new.yaml> | convert <ファイルかフォルダ>... (古い形 (tracks:) の譜面を配線の形 (nodes:) に。-o なしはその場で書き換え)
GUI は別の実行ファイル infinity-bgm

トランジションの種類: TRANSITIONS (all = 組み込みの 7 種、mix のみ)
テンポの伸縮 (--stretch): auto = 次の曲へゆっくり寄せ、カットイン系で歩み寄る (既定)、off = 伸縮しない、
  倍率 (0.95〜1.05、mix のみ) = 再生中の曲を常にその倍率で鳴らす (検証用)
どのコマンドにも付けられるもの: [--plugin-dir DIR]... [--no-default-plugins]
--plugin-dir DIR: プラグイン (組み込みの音源・エフェクトも) を探す場所を足す (何回でも。書いた順に先に探す)。
  その後に ./plugins、実行ファイルと同じ階層の plugins を探す。同じ名前が複数あれば先に見つけたもの
--no-default-plugins: ./plugins と実行ファイルの横の plugins を探さない (--plugin-dir だけ)
--save-dir DIR: 再生した譜面の保存先 (play。既定 ./scores)
--render-threads N: 1 曲の描画に使うスレッド数 (既定は min(2, 論理コア数 − 1)。トラックを並列に描く。数で PCM は変わらない)
明るさ (--mood): -2 = very-dark (とても暗い), -1 = dark, 0 = neutral (中間), +1 = bright, +2 = very-bright (とても明るい), auto (おまかせ、既定)";

/// `--stretch` の値
fn parse_tempo(v: &str, fixed: bool) -> Result<TempoMode, String> {
    match v {
        "auto" => Ok(TempoMode::Auto),
        "off" => Ok(TempoMode::Off),
        _ if fixed => v
            .parse::<f64>()
            .ok()
            .filter(|r| (r - 1.0).abs() <= dj::MAX_DJ_STRETCH + 1e-9)
            .map(TempoMode::Fixed)
            .ok_or(format!("--stretch は auto / off / 0.95〜1.05 ('{v}')")),
        _ => Err(format!("--stretch は auto か off ('{v}')")),
    }
}

/// 伸縮の倍率の表示 (例 "+3.1%")
fn pct(r: f64) -> String {
    format!("{:+.1}%", (r - 1.0) * 100.0)
}

/// 表示用のジャンル名 (組み込みは enum の名前、データのジャンルは表示名)
fn genre_name(d: &compose::GenreDef) -> String {
    d.genre
        .map_or_else(|| d.label.to_string(), |g| format!("{g:?}"))
}

/// 使い方 (ジャンルの一覧は登録簿 compose::genres、繋ぎ方は dj::registry から作る)
fn usage() -> String {
    let kinds: Vec<_> = TransitionKind::registered().map(|k| k.name()).collect();
    USAGE
        .replace("GENRES", &compose::genre_names("|"))
        .replace("TRANSITIONS", &kinds.join(", "))
}

fn main() -> ExitCode {
    if let Some(w) = DEBUG_BUILD_WARNING {
        eprintln!("\n*** 警告: {w} ***\n");
    }
    // 引数なし (ダブルクリックなど): 既定の設定で画面なしの無限再生を始める
    let bare = std::env::args().len() <= 1;
    if bare {
        eprintln!(
            "infinity-bgm-cli {} (画面なしの再生を既定の設定で始めます。止めるには Ctrl+C か、この窓を閉じる)\n\
             ふだん使うには、画面のある infinity-bgm{} をおすすめします。\n",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::EXE_SUFFIX
        );
    }
    let result =
        ibgm_player::startup::load_plugins(std::env::args().skip(1).collect()).and_then(|args| {
            match args.first().map(String::as_str) {
                None if bare => cmd_play(&[]),
                Some("render") => cmd_render(&args[1..]),
                Some("mix") => cmd_mix(&args[1..]),
                Some("play") => cmd_play(&args[1..]),
                Some("generate") => cmd_generate(&args[1..]),
                Some("bench") => cmd_bench(&args[1..]),
                Some("convert") => cmd_convert(&args[1..]),
                _ => Err(usage()),
            }
        });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("エラー: {e}");
            if bare {
                // ダブルクリックで開いたコンソールがすぐ閉じて、エラーが読めなくなるのを防ぐ
                eprintln!("Enter キーで閉じます");
                let _ = std::io::stdin().read_line(&mut String::new());
            }
            ExitCode::FAILURE
        }
    }
}

fn cmd_render(args: &[String]) -> Result<(), String> {
    let (mut input, mut output, mut bits) = (None, None, 16u16);
    let mut threads = render::default_threads();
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
            "--render-threads" => {
                threads = engine::parse_render_threads(
                    it.next().ok_or("--render-threads の値がありません")?,
                )?
            }
            _ if input.is_none() => input = Some(a.clone()),
            _ => return Err(format!("不明な引数 '{a}'\n{}", usage())),
        }
    }
    let (Some(input), Some(output)) = (input, output) else {
        return Err(usage());
    };
    let text = std::fs::read_to_string(&input).map_err(|e| format!("{input}: {e}"))?;
    let score = Score::from_yaml(&text).map_err(|e| format!("{input}: {e}"))?;

    let t0 = Instant::now();
    let r = render::render_with(&score, threads, || {}).map_err(|e| format!("{input}: {e}"))?;
    let elapsed = t0.elapsed();
    for w in &r.warnings {
        eprintln!("警告: {w}");
    }

    write_wav(&output, &r.pcm, r.meta.sample_rate, bits).map_err(|e| format!("{output}: {e}"))?;

    let frames = r.pcm.len() / 2;
    let peak = r.pcm.iter().fold(0f32, |m, x| m.max(x.abs()));
    let rms =
        (r.pcm.iter().map(|x| (*x as f64).powi(2)).sum::<f64>() / r.pcm.len().max(1) as f64).sqrt();
    // renderer が 0 にした NaN・無限大の数 (docs/node_graph.md 10.3 の N1)
    let nan = r.nonfinite;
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
    // 0 dBFS を超えたサンプル (超えた時だけ。WAV は ±1 で切る。docs/node_graph.md 4.12)
    let over = r.pcm.iter().filter(|x| x.abs() > 1.0).count();
    if over > 0 {
        println!("0 dBFS を超えたサンプル {over} (±1 で切って書きました)");
    }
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
    let mut mood = None;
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
            "--priority" => {
                let v = val()?;
                cfg.priority = engine::Priority::parse(&v)
                    .ok_or(format!("--priority は low か normal ('{v}')"))?
            }
            "--volume" => cfg.volume = val()?.parse().map_err(|e| format!("--volume: {e}"))?,
            "--render-threads" => cfg.render_threads = engine::parse_render_threads(&val()?)?,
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
                    genres.push(compose::parse_genre(g)?.id);
                }
            }
            "--mood" => mood = compose::parse_mood(&val()?)?,
            "--stretch" => cfg.tempo = parse_tempo(&val()?, false)?,
            _ => files.push(a.clone()),
        }
    }
    for f in &files {
        load(f)?;
    }
    let save_dir = cfg
        .save_dir
        .get_or_insert_with(engine::default_save_dir)
        .clone();
    let mut i = 0;
    // 譜面ファイルの指定が無ければ作曲し続ける
    let mut compose_next = compose::Endless::new(cfg.seed);
    let t0 = Instant::now();
    let supplier: Supplier = Box::new(move |opts| {
        if files.is_empty() {
            let genres = if genres.is_empty() {
                &opts.genres
            } else {
                &genres
            };
            let s = compose_next.next(genres, opts.after.as_ref(), mood);
            if compose_next.rerolls > 0 {
                println!(
                    "[{:>7.1}s] 直近の曲と似ないよう選び直した: {} 回 ({})",
                    t0.elapsed().as_secs_f64(),
                    compose_next.rerolls,
                    s.title
                );
            }
            return Ok(s);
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
                "[{:>7.1}s] トランジション #{seen}: {}{}{}{} {:.1}→{:.1} bpm (伸縮 A {} / B {})",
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
                r.bpm.1,
                pct(r.stretch.0),
                pct(r.stretch.1)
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
            "{} {}/{} {} 小節{} {:.1}bpm ({}) {}{}",
            c.title,
            mmss(c.position),
            mmss(c.length),
            c.section.as_deref().unwrap_or("-"),
            c.bar,
            c.bpm,
            pct(c.speed),
            c.key,
            c.mood
                .map_or(String::new(), |m| format!(" 明るさ {:+.2}", m.brightness))
        ),
        None => "(準備中)".into(),
    };
    if let Some(n) = &s.next {
        line += &format!(" | 次: {}", n.title);
    }
    if let Some((t, _, p)) = &s.rendering {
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
    // 出力の遅延の見積もり: リングバッファ + デバイス側 (コールバック 1 回のフレーム数, その先頭が鳴るまで)
    line += &format!(
        " | 遅延 {:.1}+{:.1} ms (cb {} fr, {:.1} ms)",
        s.latency.0 * 1e3,
        s.latency.1 * 1e3,
        s.callback.0,
        s.callback.1 * 1e3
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
    let mut tempo = TempoMode::Auto;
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
            "--stretch" => tempo = parse_tempo(&val()?, true)?,
            _ => files.push(a.clone()),
        }
    }
    let ([fa, fb], Some(output)) = (&files[..], output) else {
        return Err(usage());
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
        dj.tempo = tempo;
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
        let sr = ibgm_core::SAMPLE_RATE as f64;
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
        write_wav(&path, out, ibgm_core::SAMPLE_RATE, 16).map_err(|e| format!("{path}: {e}"))?;
        let st = dj::pcm_stats(out);
        // クリックと無音はトランジションの前後 1 秒だけで見る
        let near = dj::pcm_stats(
            &pcm[rec.start.saturating_sub(48_000) as usize * 2
                ..((rec.end + 48_000) as usize * 2).min(pcm.len())],
        );
        let al = dj::verify_alignment(&sa, &sb, rec.kind, loop_bars, tempo)?;
        println!(
            "{:<12} {:>6.1}〜{:>6.1} 秒 (B 入り {:>6.1}, {:.1}→{:.1} bpm, 伸縮 A {} / B {})  peak {:.3}  NaN {}  最長無音 {:.2} 秒  クリック {:.1}  拍ずれ最大 {:.2} ms (比べた数 {})  -> {path}",
            rec.label(),
            (rec.start - from) as f64 / sr,
            (rec.end - from) as f64 / sr,
            (rec.enter - from) as f64 / sr,
            rec.bpm.0,
            rec.bpm.1,
            pct(rec.stretch.0),
            pct(rec.stretch.1),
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

/// 古い形 (`tracks:`・`master:`) の譜面を配線の形 (`nodes:`) に変換する (docs/node_graph.md 8.3)。`-o` は 1 ファイルのとき。
/// `-o` が無ければその場で書き換え、フォルダはその中の .yaml を全部。既に配線の形のファイルは飛ばす
fn cmd_convert(args: &[String]) -> Result<(), String> {
    let (mut inputs, mut output) = (vec![], None);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "-o" | "--output" => output = Some(it.next().ok_or("-o に値がありません")?.clone()),
            _ => inputs.push(std::path::PathBuf::from(a)),
        }
    }
    if inputs.is_empty() || (output.is_some() && (inputs.len() > 1 || inputs[0].is_dir())) {
        return Err(usage());
    }
    let mut files = vec![];
    for p in inputs {
        if p.is_dir() {
            let mut v: Vec<_> = std::fs::read_dir(&p)
                .map_err(|e| format!("{}: {e}", p.display()))?
                .flatten()
                .map(|e| e.path())
                .filter(|f| f.extension().is_some_and(|x| x == "yaml"))
                .collect();
            v.sort();
            files.extend(v);
        } else {
            files.push(p);
        }
    }
    let mut failed = 0;
    for f in &files {
        let text = std::fs::read_to_string(f).map_err(|e| format!("{}: {e}", f.display()))?;
        if !ibgm_core::draft::Draft::is_old(&text) {
            eprintln!("{}: 既に配線の形です (飛ばします)", f.display());
            continue;
        }
        let to = output.as_ref().map_or(f.clone(), std::path::PathBuf::from);
        match ibgm_core::draft::Draft::convert(&text)
            .and_then(|y| std::fs::write(&to, y).map_err(|e| e.to_string()))
        {
            Ok(()) => eprintln!("{} → {}", f.display(), to.display()),
            Err(e) => {
                eprintln!("{}: {e}", f.display());
                failed += 1;
            }
        }
    }
    if failed > 0 {
        return Err(format!("{failed} 個のファイルを変換できませんでした"));
    }
    Ok(())
}

/// 作曲して譜面 (YAML) を書き出す。-o を省略すると標準出力へ。--stats でメロディの品質指標を表示する
fn cmd_generate(args: &[String]) -> Result<(), String> {
    use compose::{Options, genres};
    let (mut genre, mut seed, mut output, mut stats) = (None, None, None, false);
    let mut opts = Options::default();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().cloned().ok_or(format!("{a} に値がありません"));
        match a.as_str() {
            "--genre" => genre = Some(compose::parse_genre(&val()?)?),
            "--seed" => seed = Some(val()?.parse::<u64>().map_err(|e| format!("--seed: {e}"))?),
            "--bpm" => opts.bpm = Some(val()?.parse::<f64>().map_err(|e| format!("--bpm: {e}"))?),
            "--title" => opts.title = Some(val()?),
            "--mood" => opts.mood = compose::parse_mood(&val()?)?,
            // 前の曲の譜面に合わせる (テンポ・キー・イントロのコード)
            "--after" => {
                let f = val()?;
                let y = std::fs::read_to_string(&f).map_err(|e| format!("{f}: {e}"))?;
                let prev = Score::from_yaml(&y).map_err(|e| format!("{f}: {e}"))?;
                opts.after = Some(compose::After::of(&prev));
            }
            "-o" | "--output" => output = Some(val()?),
            "--stats" => stats = true,
            _ => return Err(format!("不明な引数 '{a}'\n{}", usage())),
        }
    }
    // 省略時は時刻から決める (表示するので同じ曲を再生成できる)
    let seed = seed.unwrap_or_else(|| {
        let t = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default();
        t.as_nanos() as u64 % 1_000_000_000
    });
    // ジャンルの省略時: --after があれば前の曲のテンポに近いジャンルから (重ねる繋ぎの前提)、無ければシードから
    let genre = genre.unwrap_or_else(|| match &opts.after {
        Some(a) => {
            let all: Vec<_> = genres().iter().collect();
            compose::next_genre(&all, Some(a), &[], (seed % 1000) as f64 / 1000.0)
        }
        None => &genres()[(seed % genres().len() as u64) as usize],
    });
    let (lo, hi) = compose::bpm_range(genre);
    let gname = genre_name(genre);
    if let Some(b) = opts.bpm.filter(|b| !(lo..=hi).contains(b)) {
        eprintln!(
            "注意: {b} BPM は {} の範囲 ({lo}〜{hi}) の外です (そのまま使います)",
            gname
        );
    }
    let draft = compose::generate_draft(genre, seed, &opts);
    let score = draft.lower()?;
    if let Some(a) = &opts.after
        && (score.tempo[0].bpm - a.bpm).abs() > compose::OVERLAP_STEP
    {
        eprintln!(
            "注意: 前の曲 ({} BPM) と {} BPM 離れていて、拍を重ねる繋ぎに向きません ({} の範囲 {lo}〜{hi})",
            a.bpm,
            (score.tempo[0].bpm - a.bpm).abs(),
            gname
        );
    }
    let yaml = score.to_yaml()?;
    match &output {
        Some(o) => std::fs::write(o, &yaml).map_err(|e| format!("{o}: {e}"))?,
        None => print!("{yaml}"),
    }
    let secs = score.bars as f64 * 240.0 / score.tempo[0].bpm;
    eprintln!(
        "{} ({}, seed {seed}, {} BPM, {} {:?}, {} 小節, {}:{:02}, 明るさ {:+.2} ({}))",
        score.title,
        gname,
        score.tempo[0].bpm,
        score.key[0].root,
        score.key[0].scale,
        score.bars,
        secs as u32 / 60,
        secs as u32 % 60,
        score.mood.map_or(0.0, |m| m.brightness),
        compose::mood_label(opts.mood)
    );
    if stats {
        eprintln!("{}", compose::analyze(&draft));
    }
    Ok(())
}

/// レンダリング速度の計測。作曲 → レンダリングを数曲行い、曲の長さ・レンダリング時間・実時間比を出す。
/// 続けて、エフェクトごとに 1 音のあと無音を長く流し、音のある区間と無音の区間の速さを比べる
/// (非正規化数で遅くなっていれば無音の区間が遅い)。配信中 (OBS + ゲーム) に実行して余裕を見る用
fn cmd_bench(args: &[String]) -> Result<(), String> {
    use compose::{Options, generate};
    use engine::{Priority, set_thread_priority};
    use render::FLUSH_DENORMALS;
    use std::sync::atomic::Ordering::Relaxed;
    let (mut songs, mut genres, mut seed) = (5usize, vec![], 1u64);
    let (mut priority, mut fx) = (Priority::Low, true);
    let mut threads = render::default_threads();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().cloned().ok_or(format!("{a} の値がありません"));
        match a.as_str() {
            "--songs" => {
                songs = val()?
                    .parse::<usize>()
                    .map_err(|e| format!("--songs: {e}"))?
                    .max(1)
            }
            "--seed" => seed = val()?.parse().map_err(|e| format!("--seed: {e}"))?,
            "--genre" => {
                for g in val()?.split(',') {
                    genres.push(compose::parse_genre(g)?);
                }
            }
            "--priority" => {
                let v = val()?;
                priority =
                    Priority::parse(&v).ok_or(format!("--priority は low か normal ('{v}')"))?
            }
            "--render-threads" => threads = engine::parse_render_threads(&val()?)?,
            "--no-ftz" => FLUSH_DENORMALS.store(false, Relaxed),
            "--no-fx" => fx = false,
            _ => return Err(format!("不明な引数 '{a}'\n{}", usage())),
        }
    }
    if genres.is_empty() {
        genres = compose::genres().iter().collect();
    }
    let ftz = if !cfg!(target_arch = "x86_64") {
        "対象外 (x86-64 以外は不要)"
    } else if FLUSH_DENORMALS.load(Relaxed) {
        "ON"
    } else {
        "OFF (--no-ftz)"
    };
    println!(
        "CPU: {} ({} 論理コア)",
        cpu_name(),
        std::thread::available_parallelism().map_or(0, |n| n.get())
    );
    println!(
        "ビルド: {}, {} {}, SIMD: {}",
        if cfg!(debug_assertions) {
            "debug (遅い!)"
        } else {
            "release"
        },
        std::env::consts::OS,
        std::env::consts::ARCH,
        target_features()
    );
    println!(
        "FTZ/DAZ: {ftz}, 計測スレッドの優先度: {} (再生中のワーカーと同じ。描画 {threads} スレッド、間引きなしの全速)",
        priority.label()
    );
    // 再生中のワーカーと同じく、優先度を設定した別スレッドで回す
    std::thread::scope(|sc| {
        sc.spawn(|| {
            set_thread_priority(priority);
            let (mut total_len, mut total_time) = (0.0, 0.0);
            println!("\nジャンル    シード   長さ  レンダリング  実時間比  曲名");
            for i in 0..songs {
                let g = genres[i % genres.len()];
                let sd = seed + i as u64;
                let score = generate(g, sd, &Options::default());
                let t0 = Instant::now();
                let r = render::render_with(&score, threads, move || set_thread_priority(priority))
                    .expect("生成した譜面はレンダリングできる");
                let t = t0.elapsed().as_secs_f64();
                let len = r.meta.total_frames as f64 / ibgm_core::SAMPLE_RATE as f64;
                (total_len, total_time) = (total_len + len, total_time + t);
                println!(
                    "{:<10} {sd:>6} {:>3}:{:02} {t:>9.2} 秒 {:>8.1}x  {}",
                    genre_name(g),
                    len as u64 / 60,
                    len as u64 % 60,
                    len / t,
                    score.title
                );
            }
            println!(
                "合計: 曲 {total_len:.0} 秒を {total_time:.1} 秒 (実時間比 {:.1}x、3 分の曲あたり {:.1} 秒)",
                total_len / total_time,
                180.0 * total_time / total_len
            );
            if fx {
                bench_fx_silence();
            }
        });
    });
    if let Some(w) = DEBUG_BUILD_WARNING {
        println!("\n*** 警告: {w} ***");
    }
    Ok(())
}

/// エフェクトごとに、1 音 (1 小節) のあと 60 秒の無音を流し、音のある区間と無音の区間で音声 1 秒あたりの
/// 処理時間を比べる。無音の区間の出力に残る非正規化数の数も数える (状態が非正規化数に張り付いている目安)
fn bench_fx_silence() {
    let fxs = [
        ("(なし)", ""),
        ("reverb", "{ type: reverb, mix: 0.5 }"),
        ("delay", "{ type: delay, feedback: 0.6, lowcut: 200 }"),
        ("eq", "{ type: eq, hp: 80, lp: 8000, mid: 3 }"),
        ("filter", "{ type: filter, cutoff: 800, reso: 0.7 }"),
        ("phaser", "{ type: phaser }"),
        ("flanger", "{ type: flanger, feedback: 0.7 }"),
        ("comp", "{ type: comp, threshold: -30 }"),
    ];
    println!(
        "\n無音での負荷 (パッド 8 トラック × fx。1 音のあと 60 秒の無音。音声 1 秒あたりの処理時間):"
    );
    println!("fx            音あり      無音     比  無音中の非正規化数");
    // 120 BPM で 1 小節 = 2 秒。1 小節目だけ鳴らし、11 小節目以降 (60 秒) を無音の区間として測る
    const BAR: u64 = 96_000;
    for (name, spec) in fxs {
        let tracks: String = (0..8)
            .map(|i| {
                format!(
                    "- {{ name: t{i}, inst: {{ type: synth, preset: pad }}, fx: [{spec}], clips: [{{ clip: n, at: 1 }}] }}\n"
                )
            })
            .collect();
        let yaml = format!(
            "title: t\ngenre: pianohouse\nbars: 41\ntempo: [{{ at: 1, bpm: 120 }}]\n\
             key: [{{ at: 1, root: C, scale: major }}]\n\
             clips: {{ n: {{ notes: \"1 3 5 1\" }} }}\ntracks:\n{tracks}"
        );
        // 作曲のまとまりの形で組んで下ろす
        let score = ibgm_core::draft::Draft::from_yaml(&yaml)
            .and_then(|d| d.lower())
            .expect("bench の譜面");
        let mut r = ibgm_core::Renderer::new(&score).expect("bench の譜面");
        let mut buf = vec![0f32; 4096 * 2];
        let (mut t_sound, mut len_sound, mut t_quiet, mut subnormal) = (0.0, 0, 0.0, 0usize);
        while !r.is_done() {
            let at = r.position();
            let t0 = Instant::now();
            let n = r.render_block(&mut buf);
            let t = t0.elapsed().as_secs_f64();
            if at < BAR {
                (t_sound, len_sound) = (t_sound + t, len_sound + n);
            } else if at >= 10 * BAR {
                t_quiet += t;
                subnormal += buf[..n * 2].iter().filter(|x| x.is_subnormal()).count();
            }
        }
        let quiet_len = (r.total_frames() - 10 * BAR) as f64 / 48_000.0;
        let a = t_sound / (len_sound as f64 / 48_000.0) * 1e3;
        let b = t_quiet / quiet_len * 1e3;
        println!(
            "{name:<10} {a:>8.2}ms {b:>8.2}ms {:>5.1}x {subnormal:>10}",
            b / a
        );
    }
}

/// CPU 名 (取れなければ "不明")
fn cpu_name() -> String {
    let run = |cmd: &str, args: &[&str]| {
        std::process::Command::new(cmd)
            .args(args)
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
    };
    let name = if cfg!(target_os = "macos") {
        run("sysctl", &["-n", "machdep.cpu.brand_string"])
    } else if cfg!(windows) {
        run(
            "reg",
            &[
                "query",
                r"HKLM\HARDWARE\DESCRIPTION\System\CentralProcessor\0",
                "/v",
                "ProcessorNameString",
            ],
        )
        .and_then(|s| s.split("REG_SZ").nth(1).map(str::to_string))
    } else {
        std::fs::read_to_string("/proc/cpuinfo").ok().and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("model name"))
                .and_then(|l| l.split(':').nth(1).map(str::to_string))
        })
    };
    name.map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "不明".into())
}

/// コンパイル時に有効な SIMD 拡張 (target-cpu の目安)
fn target_features() -> &'static str {
    if cfg!(target_feature = "avx2") {
        "AVX2 まで (x86-64-v3 以上)"
    } else if cfg!(target_feature = "sse4.2") {
        "SSE4.2 まで (x86-64-v2)"
    } else if cfg!(target_feature = "neon") {
        "NEON"
    } else {
        "既定 (SSE2 まで)"
    }
}
