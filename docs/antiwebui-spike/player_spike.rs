//! AntiWebUI で音楽プレイヤー GUI の要素を一通り試す検証サンプル。
//! 音声エンジン役のスレッドが 30Hz で状態を送り、UI は ui_channel で受けて signal に入れる。

use anti_webui::prelude::svg::kurbo::BezPath;
use anti_webui::prelude::*;
use std::sync::mpsc;
use std::time::{Duration, Instant};

const BANDS: usize = 32;
const WAVE: usize = 256;

/// エンジン -> UI (Send であれば何でもよい)
struct Frame {
    now_playing: String,
    next: String,
    position: f32, // 0..1
    level: [f32; 2],
    spectrum: [f32; BANDS],
    wave: Vec<f32>,
}

/// UI -> エンジン
#[derive(Debug)]
enum Cmd {
    PlayPause,
    Skip,
    Volume(f32),
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Transition {
    Cut,
    Crossfade,
    BeatMatch,
}

fn engine(tx: UiSender<Frame>, rx: mpsc::Receiver<Cmd>) {
    // SPIKE_HZ: 送信頻度 (既定 30)。0 なら送らない (アイドル計測用)
    let hz: u64 = std::env::var("SPIKE_HZ").ok().and_then(|v| v.parse().ok()).unwrap_or(30);
    if hz == 0 {
        rx.iter().for_each(|cmd| eprintln!("[engine] {cmd:?}"));
        return;
    }
    let period = Duration::from_millis(1000 / hz);
    let start = Instant::now();
    let (mut playing, mut vol, mut track) = (true, 0.8f32, 0u32);
    loop {
        while let Ok(cmd) = rx.try_recv() {
            eprintln!("[engine] {cmd:?}");
            match cmd {
                Cmd::PlayPause => playing = !playing,
                Cmd::Skip => track += 1,
                Cmd::Volume(v) => vol = v,
            }
        }
        let t = start.elapsed().as_secs_f32();
        let amp = if playing { vol } else { 0.0 };
        tx.send(Frame {
            now_playing: format!("曲 #{track}  ちくたく BGM {}", if playing { "▶" } else { "⏸" }),
            next: format!("次: 曲 #{}", track + 1),
            position: (t / 30.0).fract(),
            level: [amp * (0.6 + 0.4 * (t * 7.0).sin().abs()), amp * (0.6 + 0.4 * (t * 5.0).cos().abs())],
            spectrum: std::array::from_fn(|i| amp * (0.5 + 0.5 * (t * 3.0 + i as f32 * 0.4).sin()) / (1.0 + i as f32 * 0.05)),
            wave: (0..WAVE).map(|i| amp * (i as f32 * 0.15 + t * 20.0).sin() * (i as f32 * 0.02 + t).cos()).collect(),
        });
        std::thread::sleep(period);
    }
}

fn meter(v: impl Fn() -> f32 + 'static) -> Div {
    div().w(14.0).h(120.0).bg(Color::from_rgb(0x222222)).flex().flex_col().justify_end().child(
        div().w_full().bg(Color::from_rgb(0x22c55e)).dyn_style(move |s| s.h(pct(v().clamp(0.0, 1.0) * 100.0))),
    )
}

fn root() -> impl IntoView {
    let now_playing = signal(String::new());
    let next = signal(String::new());
    let position = signal(0.0f32);
    let level = signal([0.0f32; 2]);
    let spectrum = signal([0.0f32; BANDS]);
    let wave = signal(vec![0.0f32; WAVE]);
    let frames = signal(0u64);

    // 別スレッド -> UI スレッド。クロージャは UI スレッドで batch 内で呼ばれる
    // SPIKE_FREEZE=wave,spec,level,text: 指定したものを更新しない (どこが再描画を生むかの切り分け用)
    let freeze = std::env::var("SPIKE_FREEZE").unwrap_or_default();
    let on = move |k: &str| !freeze.split(',').any(|f| f == k);
    let tx = ui_channel(move |f: Frame| {
        if on("text") {
            now_playing.set(f.now_playing);
            next.set(f.next);
            position.set(f.position);
            frames.update(|n| *n += 1);
        }
        if on("level") { level.set(f.level) }
        if on("spec") { spectrum.set(f.spectrum) }
        if on("wave") { wave.set(f.wave) }
    });
    // shared_signal: どのスレッドからでも set でき、読んだ UI スレッドの effect が走る
    let engine_load = shared_signal(0u32);
    {
        let load = engine_load.clone();
        std::thread::spawn(move || {
            for i in 0.. {
                load.set(i % 100);
                std::thread::sleep(Duration::from_millis(500));
            }
        });
    }
    let (cmd_tx, cmd_rx) = mpsc::channel();
    std::thread::spawn(move || engine(tx, cmd_rx));

    // ログで 1 秒あたりの受信数を確認する
    fn report(frames: Signal<u64>, last: u64) {
        set_timeout(Duration::from_secs(1), move || {
            let n = frames.get_untracked();
            // text を止めたときは 0 になる
            eprintln!("[ui] frames/s = {}", n - last);
            report(frames, n);
        });
    }
    report(frames, 0);
    // SPIKE_QUIT_AFTER=秒: 自分で窓を閉じて正常終了する (FRAME_STATS の集計を出させるため)
    if let Some(secs) = std::env::var("SPIKE_QUIT_AFTER").ok().and_then(|v| v.parse().ok()) {
        set_timeout(Duration::from_secs(secs), close_window);
    }

    let volume = signal(0.8f32);
    let c = cmd_tx.clone();
    effect(move || c.send(Cmd::Volume(volume.get())).unwrap());
    let genres: Vec<(&str, Signal<bool>)> = ["Jazz", "Lo-fi", "Classic", "Game"].into_iter().map(|g| (g, signal(true))).collect();
    let device = signal(0usize);
    let transition = signal(Transition::Crossfade);
    let loop_on = signal(false);
    let picked = signal(String::from("(未選択)"));

    let (c1, c2) = (cmd_tx.clone(), cmd_tx);
    page().flex().flex_col().gap(10.0).p(16.0)
        .child(heading(move || now_playing.get()))
        .child(label(move || next.get()))
        .child(if std::env::var_os("SPIKE_PLAIN_PROGRESS").is_some() {
            // トランジション無しの自作バー (progress_bar は幅に 200ms の transition が付いている)
            div().h(6.0).bg(Color::from_rgb(0xd0d7de)).child(div().h_full().bg(Color::from_rgb(0x0969da)).dyn_style(move |s| s.w(pct(position.get() * 100.0))))
        } else {
            progress_bar(move || position.get())
        })
        .child(div().flex().flex_row().gap(8.0)
            .child(primary_button("再生/一時停止").on_click(move |_| c1.send(Cmd::PlayPause).unwrap()))
            .child(button("スキップ").on_click(move |_| c2.send(Cmd::Skip).unwrap()))
            .child(toggle_button(loop_on, "ループ"))
            .child(button("ファイルを開く…").on_click(move |_| {
                // UI スレッド (macOS ではメインスレッド) で同期ダイアログ
                if let Some(p) = rfd::FileDialog::new().add_filter("audio", &["mp3", "flac", "wav", "ogg"]).pick_file() {
                    picked.set(p.display().to_string());
                }
            }))
            .child(label(move || picked.get())))
        .child(div().flex().flex_row().gap(8.0).items_center()
            .child(label("音量"))
            .child(slider(volume, 0.0, 1.0).w(200.0))
            .child(label(move || format!("{:.0}%", volume.get() * 100.0))))
        .child(div().flex().flex_row().gap(16.0)
            .children(genres.into_iter().map(|(g, on)| div().flex().gap(4.0).items_center().child(switch(on)).child(label(g)))))
        .child(div().flex().flex_row().gap(16.0).items_start()
            .child(select(device, vec![(0, "既定の出力".into()), (1, "BlackHole 2ch".into()), (2, "USB DAC".into())]).w(200.0))
            .child(radio_group(transition, vec![(Transition::Cut, "カット".into()), (Transition::Crossfade, "クロスフェード".into()), (Transition::BeatMatch, "ビートマッチ".into())])))
        .child(div().flex().flex_row().gap(12.0).items_end()
            .child(meter(move || level.get()[0]))
            .child(meter(move || level.get()[1]))
            // スペクトラム: div の高さを dyn_style で変えるだけ
            .child(div().flex().flex_row().items_end().gap(2.0).h(120.0)
                .children((0..BANDS).map(|i| div().w(6.0).bg(Color::from_rgb(0x3b82f6))
                    .dyn_style(move |s| s.h(pct(spectrum.with(|v| v[i]).clamp(0.0, 1.0) * 100.0))))))
            // 波形: SVG の path をクロージャで毎回作る
            .child(svg().w(400.0).h(120.0).view_box(0.0, 0.0, 400.0, 120.0).bg(Color::from_rgb(0x111111))
                .child(svg::path(move || wave.with(|w| {
                    let mut p = BezPath::new();
                    for (i, v) in w.iter().enumerate() {
                        let pt = (i as f64 * 400.0 / (WAVE - 1) as f64, 60.0 - *v as f64 * 55.0);
                        if i == 0 { p.move_to(pt) } else { p.line_to(pt) }
                    }
                    p
                })).stroke(Color::from_rgb(0xf59e0b)).stroke_width(1.5).fill_none())))
        .child(label(move || format!("engine load (shared_signal): {}  / 受信 {} 回 / 出力 {} / 繋ぎ {:?} / loop {}",
            engine_load.get(), frames.get(), device.get(), transition.get(), loop_on.get())))
}

fn main() {
    App::new().title("player-spike").size(960, 640).run(root).unwrap();
}
