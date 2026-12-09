//! notes/antiwebui.md のチートシートがそのままコンパイルできることの確認用
#![allow(float_literal_f32_fallback)]
use std::time::Duration;
struct Frame { now_playing: String, level: [f32; 2], wave: Vec<f32> }
fn make_frame() -> Frame { Frame { now_playing: "x".into(), level: [0.5; 2], wave: vec![0.0; 256] } }
#[allow(dead_code)]
enum Cmd { PlayPause, Volume(f32) }
#[derive(Clone, Copy, PartialEq)]
enum Transition { Cut, Crossfade }
use anti_webui::prelude::*;
use anti_webui::prelude::svg::kurbo::BezPath;

fn main() {
    App::new().title("player-spike").size(960, 640).run(root).unwrap();
}

fn root() -> impl IntoView {
    // signal (UI スレッド専用)
    let now_playing = signal(String::new());
    let level = signal([0.0f32; 2]);
    let wave = signal(vec![0.0f32; 256]);

    // 別スレッド -> UI スレッド
    let tx: UiSender<Frame> = ui_channel(move |f: Frame| {
        now_playing.set(f.now_playing);   // batch の中なので 1 回の再描画にまとまる
        level.set(f.level);
        wave.set(f.wave);
    });
    std::thread::spawn(move || loop { tx.send(make_frame()); std::thread::sleep(Duration::from_millis(33)); });

    // どのスレッドからでも書ける値
    let engine_load = shared_signal(0u32);
    let w = engine_load.clone();
    std::thread::spawn(move || w.set(42));

    // UI -> エンジン
    let (cmd_tx, cmd_rx) = std::sync::mpsc::channel::<Cmd>();
    let volume = signal(0.8f32);
    let c = cmd_tx.clone();
    effect(move || { let _ = c.send(Cmd::Volume(volume.get())); });

    // タイマー (繰り返しは張り直す) / 窓を閉じる
    set_timeout(Duration::from_secs(1), || eprintln!("1s"));
    set_timeout(Duration::from_secs(60), close_window);

    let on = signal(true);
    let device = signal(0usize);
    let transition = signal(Transition::Crossfade);
    let picked = signal(String::new());

    page().flex().flex_col().gap(10.0).p(16.0)
        .child(heading(move || now_playing.get()))
        .child(label(move || format!("load {}", engine_load.get())))
        .child(progress_bar(move || 0.3))
        .child(primary_button("再生/一時停止").on_click(move |_| { let _ = cmd_tx.send(Cmd::PlayPause); }))
        .child(toggle_button(on, "ループ"))
        .child(button("ファイルを開く…").on_click(move |_| {
            if let Some(p) = rfd::FileDialog::new().add_filter("audio", &["mp3", "flac"]).pick_file() {
                picked.set(p.display().to_string());
            }
        }))
        .child(slider(volume, 0.0, 1.0).w(200.0))
        .child(switch(on))
        .child(div().flex().flex_row().items_start()
            .child(select(device, vec![(0, "既定の出力".into()), (1, "USB DAC".into())]).w(200.0))
            .child(radio_group(transition, vec![(Transition::Cut, "カット".into()), (Transition::Crossfade, "クロスフェード".into())])))
        // メーター: 高さを dyn_style で
        .child(div().w(14.0).h(120.0).bg(Color::from_rgb(0x222222)).flex().flex_col().justify_end()
            .child(div().w_full().bg(Color::from_rgb(0x22c55e))
                .dyn_style(move |s| s.h(pct(level.get()[0].clamp(0.0, 1.0) * 100.0)))))
        // 波形: 動的な path
        .child(svg().w(400.0).h(120.0).view_box(0.0, 0.0, 400.0, 120.0)
            .child(svg::path(move || wave.with(|w| {
                let mut p = BezPath::new();
                for (i, v) in w.iter().enumerate() {
                    let pt = (i as f64 * 400.0 / (w.len() - 1) as f64, 60.0 - *v as f64 * 55.0);
                    if i == 0 { p.move_to(pt) } else { p.line_to(pt) }
                }
                p
            })).stroke(Color::from_rgb(0xf59e0b)).stroke_width(1.5).fill_none()))
}
