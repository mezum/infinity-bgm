//! 静的な構成 (feature `static-builtin`。Web 版) の検査: 組み込みのプラグインを本体に直接つなぎ (wasmtime を使わない)、
//! 1 曲を作曲して描き切る。流し方: `cargo test --release -p ibgm-compose --features static-builtin --test static_builtin`

#[test]
fn compose_and_render_with_static_builtin() {
    // 本体が名前で引く組み込み (シンセ・ドラム・型のあるエフェクト・作曲が使う hardclip と fm4) が揃っている
    assert_eq!(ibgm_core::plugins::missing_builtin(), Vec::<&str>::new());
    // j-core は fm4 を使う
    let genre = ibgm_compose::parse_genre("j-core").unwrap();
    let score = ibgm_compose::generate(genre, 1, &ibgm_compose::Options::default());
    let r = ibgm_core::render(&score).unwrap();
    assert_eq!(r.nonfinite, 0);
    assert!(r.pcm.iter().all(|x| x.is_finite()));
    let peak = r.pcm.iter().fold(0f32, |m, x| m.max(x.abs()));
    assert!(peak > 0.01, "ほぼ無音 (ピーク {peak})");
}
