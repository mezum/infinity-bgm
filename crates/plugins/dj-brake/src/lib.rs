//! 繋ぎ方プラグイン `brake` (第三者と同じ形。docs/plugins.md の「繋ぎ方プラグインの書き方」)。
//!
//! ターンテーブルのブレーキ: ミックスアウト位置の 1 小節前から、A の回転を 1 小節かけて止め (音程も一緒に下がる)、
//! 止まったところで B をカットで入れる。自動選択には入らない (`--transition brake` で指定したときだけ)。

use ibgm_sdk::Registry;
use ibgm_sdk::dj::{Automation, Bars, FADE, Link, Pos, TransitionKind, ramp};

pub struct Brake;

impl TransitionKind for Brake {
    fn name(&self) -> &str {
        "brake"
    }
    fn label(&self) -> &str {
        "ブレーキ"
    }
    fn link(&self) -> Link {
        Link::Clean
    }
    fn start(&self, q: &Bars, _len: usize) -> usize {
        q.mix_out.saturating_sub(1)
    }
    fn fits(&self, q: &Bars, s: usize, _len: usize) -> bool {
        s < q.bars
    }
    /// 1 小節で止まり、そこで B が入る
    fn span(&self, bl: f64, _len: usize, _overlap: f64, _hold: f64) -> (f64, f64) {
        (bl, bl + 2.0 * FADE)
    }
    fn automation(&self, p: &Pos, u: &mut Automation) {
        // 遅くなる後半で下げていき (止まりかけの低い唸りを残さない)、B が入るところで消す
        let cut = 1.0 - ramp(p.x, p.enter, p.enter + FADE);
        u.g[0] = cut * (1.0 - ramp(p.x, 0.5 * p.bl, p.bl));
    }
    fn moves(&self) -> bool {
        true
    }
    /// 速さが 1 から 0 へ直線で落ちる (一定の摩擦で止まる)。止まった後はその位置のまま
    fn a_pos(&self, p: &Pos) -> f64 {
        let t = p.x.clamp(0.0, p.enter);
        p.a0 + t - t * t / (2.0 * p.enter)
    }
}

pub fn register(r: &mut Registry) -> Result<(), String> {
    r.add_transition(&Brake)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pos(x: f64) -> Pos {
        Pos {
            x,
            a0: 100.0,
            bl: 4.0,
            enter: 4.0,
            end: 4.0 + 2.0 * FADE,
            hold: 0.0,
            len: 0,
            entered: x >= 4.0,
        }
    }

    #[test]
    fn slows_to_a_stop_without_jumps() {
        let k = Brake;
        let (enter, end) = k.span(4.0, 0, 0.0, 0.0);
        assert_eq!((enter, end), (4.0, 4.0 + 2.0 * FADE));
        // 等速から始まり、速さは落ち続け、1 小節 (4 拍) で 2 拍進んで止まる
        let v = |x: f64| (k.a_pos(&pos(x + 1e-6)) - k.a_pos(&pos(x - 1e-6))) / 2e-6;
        assert_eq!(k.a_pos(&pos(0.0)), 100.0);
        assert!((v(0.001) - 1.0).abs() < 1e-3);
        let mut last = f64::INFINITY;
        for i in 1..40 {
            let s = v(i as f64 / 10.0);
            assert!((0.0..last).contains(&s), "{i} {s}");
            last = s;
        }
        assert!((k.a_pos(&pos(4.0)) - 102.0).abs() < 1e-12);
        assert_eq!(k.a_pos(&pos(5.0)), k.a_pos(&pos(4.0)));
    }

    #[test]
    fn fades_out_by_the_entry_and_is_not_automatic() {
        let k = Brake;
        let g = |x: f64| {
            let mut u = Automation::UNITY;
            k.automation(&pos(x), &mut u);
            u.g[0]
        };
        assert_eq!(g(0.0), 1.0);
        assert!(g(3.0) < 0.6 && g(3.0) > 0.4);
        assert_eq!(g(4.0 + FADE), 0.0);
        assert!(!k.auto());
        let mut r = Registry::new();
        register(&mut r).unwrap();
        assert!(r.transition("brake").is_some() && register(&mut r).is_err());
    }
}
