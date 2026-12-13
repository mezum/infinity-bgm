//! ADSR のエンベロープ

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) enum Stage {
    #[default]
    Idle,
    Attack,
    Decay,
    Release,
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Env {
    pub(crate) stage: Stage,
    pub(crate) level: f32,
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct EnvC {
    att: f32,
    dec: f32,
    sus: f32,
    rel: f32,
    lin: bool,
}

impl EnvC {
    /// exp: decay / release は時定数の 4 倍 (≒ -35 dB) がその秒数になる指数カーブ。
    /// lin: decay は 1 → sustain、release は 1 → 0 をその秒数で進む傾きの直線
    pub(crate) fn new(a: f32, d: f32, s: f32, r: f32, sr: f32, lin: bool) -> EnvC {
        let sus = s.clamp(0.0, 1.0);
        match lin {
            false => EnvC {
                att: 1.0 / (a.max(0.0005) * sr),
                dec: 1.0 - (-4.0 / (d.max(0.001) * sr)).exp(),
                sus,
                rel: 1.0 - (-4.0 / (r.max(0.001) * sr)).exp(),
                lin: false,
            },
            true => EnvC {
                att: 1.0 / (a.max(0.0005) * sr),
                dec: (1.0 - sus).max(1e-3) / (d.max(0.001) * sr),
                sus,
                rel: 1.0 / (r.max(0.001) * sr),
                lin: true,
            },
        }
    }
}

impl Env {
    pub(crate) fn trigger(&mut self) {
        self.stage = Stage::Attack; // 現在のレベルから立ち上げる (クリック防止)
    }
    pub(crate) fn release(&mut self) {
        if self.stage != Stage::Idle {
            self.stage = Stage::Release;
        }
    }
    #[inline]
    pub(crate) fn next(&mut self, c: &EnvC) -> f32 {
        match self.stage {
            Stage::Idle => {}
            Stage::Attack => {
                self.level += c.att;
                if self.level >= 1.0 {
                    self.level = 1.0;
                    self.stage = Stage::Decay;
                }
            }
            Stage::Decay if c.lin => {
                let d = c.sus - self.level;
                self.level += d.clamp(-c.dec, c.dec);
            }
            Stage::Decay => self.level += (c.sus - self.level) * c.dec,
            Stage::Release => {
                if c.lin {
                    self.level -= c.rel;
                } else {
                    self.level -= self.level * c.rel;
                }
                if self.level < 1e-4 {
                    self.level = 0.0;
                    self.stage = Stage::Idle;
                }
            }
        }
        self.level
    }
}
