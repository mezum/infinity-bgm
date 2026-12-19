//! `cargo web` (= `cargo xtask serve [--port N] [--interval 分] [--upstream REF]`): Web 版を手元の HTTP で配り、
//! `cargo live` と同じ監視 ([`crate::live`]) で上流を取り込んで作り直す。依存は std だけ。設計のメモは docs/web_player.md の 17 章。
//!
//! - 配るのは `target/web-player/` の静的ファイルだけ (GET のみ)。待ち受けは 127.0.0.1 だけ
//! - 開発用の口: `/__version` はいまの版 (`index.html` の `?v=` のハッシュ)。`index.html` を返すときだけ、版が変わったら
//!   曲の切れ目で再読み込みする小さなスクリプト ([`RELOAD`]) を差し込む。生成物 (`target/web-player/`) には入らない

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};

/// 差し込むスクリプト。`__V__` はこのページの版。ページの側の口 (`globalThis.infinityBgm`、player.js) を使う:
/// `restore` (開き直したときの続き。player.js が 1 回だけ読む)・`state()`・`isPlaying()`・`onBoundary` (曲の切れ目)。
/// 保存先は sessionStorage の専用の鍵で、読んだら消す (復元は 1 回きり)
const RELOAD: &str = r#"<script>
(() => {
  const K = "infinity-bgm/hot-reload", V = "__V__";
  const hook = (globalThis.infinityBgm ??= {});
  try {
    const s = sessionStorage.getItem(K);
    sessionStorage.removeItem(K);
    if (s) hook.restore = JSON.parse(s);
  } catch {}
  let want = false;
  const reload = () => {
    try { const st = hook.state?.(); if (st) sessionStorage.setItem(K, JSON.stringify(st)); } catch {}
    location.reload();
  };
  // 再生中は曲の切れ目 (次の曲へのつなぎが終わった所) まで待つ。止まっていればすぐ
  hook.onBoundary = () => { if (want) reload(); };
  setInterval(async () => {
    try {
      const v = await (await fetch("/__version", { cache: "no-store" })).text();
      if (v && v !== V && !want) { want = true; console.log("[cargo web] 新しい版があります。曲の切れ目で読み込み直します"); }
      if (want && !hook.isPlaying?.()) reload();
    } catch {}
  }, 1000);
})();
</script>
"#;

/// いまの版 (`index.html` の最初の `?v=` に続く英数字。無ければ空)
fn version(dir: &Path) -> String {
    let html = std::fs::read_to_string(dir.join("index.html")).unwrap_or_default();
    html.split_once("?v=").map_or(String::new(), |(_, r)| {
        r.chars().take_while(char::is_ascii_alphanumeric).collect()
    })
}

fn content_type(path: &str) -> &'static str {
    match path.rsplit_once('.').map(|x| x.1) {
        Some("html") => "text/html; charset=utf-8",
        Some("js" | "mjs") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("wasm") => "application/wasm",
        Some("txt") => "text/plain; charset=utf-8",
        Some("json") => "application/json",
        _ => "application/octet-stream",
    }
}

/// 1 つの要求への答え: (状態, Content-Type, 中身)。`target` は要求の行のパス (`?` 以降は無視)
pub fn respond(dir: &Path, method: &str, target: &str) -> (u16, &'static str, Vec<u8>) {
    let text = |code, s: &str| (code, "text/plain; charset=utf-8", s.as_bytes().to_vec());
    if method != "GET" {
        return text(405, "GET だけ");
    }
    let path = target.split(['?', '#']).next().unwrap_or("");
    if path == "/__version" {
        return text(200, &version(dir));
    }
    let rel = match path.strip_prefix('/') {
        Some("") => "index.html",
        Some(r) => r,
        None => return text(400, "パスは / から"),
    };
    // パスの外へ出ない: `..`・`.`・空の区切り・`\`・`:` (Windows のドライブ) を拒む
    if rel
        .split('/')
        .any(|s| s.is_empty() || s == "." || s == ".." || s.contains(['\\', ':']))
    {
        return text(403, "そのパスは配れません");
    }
    let Ok(body) = std::fs::read(dir.join(rel)) else {
        return text(
            404,
            "ありません (cargo web の最初のビルドが終わるまで待ってください)",
        );
    };
    if rel == "index.html" {
        let html = String::from_utf8_lossy(&body);
        let script = RELOAD.replace("__V__", &version(dir));
        let html = match html.rfind("</body>") {
            Some(i) => format!("{}{script}{}", &html[..i], &html[i..]),
            None => format!("{html}{script}"),
        };
        return (200, content_type(rel), html.into_bytes());
    }
    (200, content_type(rel), body)
}

fn handle(dir: &Path, mut s: TcpStream) -> std::io::Result<()> {
    s.set_read_timeout(Some(std::time::Duration::from_secs(5)))?;
    let mut r = BufReader::new(&s);
    let mut line = String::new();
    r.read_line(&mut line)?;
    // 見出しは読み捨てる (中身の無い GET だけを扱う)
    let mut h = String::new();
    while r.read_line(&mut h)? > 2 {
        h.clear();
    }
    let mut it = line.split_whitespace();
    let (m, t) = (it.next().unwrap_or(""), it.next().unwrap_or(""));
    let (code, ctype, body) = respond(dir, m, t);
    let reason = match code {
        200 => "OK",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        _ => "Bad Request",
    };
    write!(
        s,
        "HTTP/1.1 {code} {reason}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    s.write_all(&body)
}

/// `dir` を `listener` で配り続ける (接続ごとにスレッド。ブラウザは何もしない接続を先に開いておくことがあるので)
pub fn serve(dir: PathBuf, listener: TcpListener) {
    for s in listener.incoming().flatten() {
        let dir = dir.clone();
        std::thread::spawn(move || handle(&dir, s));
    }
}

/// `serve [--port N] [--interval 分] [--upstream REF]`
pub fn main_with(args: &[String]) -> Result<(), String> {
    let mut port = 8000u16;
    let mut rest = vec![];
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "--port" {
            let v = it.next().ok_or("--port の値がありません")?;
            port = v.parse().map_err(|e| format!("--port: {e}"))?;
        } else {
            rest.push(a.clone());
        }
    }
    let mut live = crate::live::parse(&rest)?;
    // 作り直しは `cargo xtask web` と同じ (動いているこの exe を呼ぶ。cargo run し直すと Windows では自分を上書きできない)
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    live.build = vec![exe.to_string_lossy().into_owned(), "web".into()];
    live.run_app = false;
    let dir = crate::target(&crate::root()?).join("web-player");
    let listener =
        TcpListener::bind(("127.0.0.1", port)).map_err(|e| format!("127.0.0.1:{port}: {e}"))?;
    crate::live::log(&format!(
        "http://127.0.0.1:{port}/ で配ります (最初のビルドのあとに開く。{} を {:.1} 分ごとに確認し、変わったら作り直してページを曲の切れ目で読み込み直します)",
        live.upstream,
        live.interval.as_secs_f64() / 60.0
    ));
    std::thread::spawn(move || serve(dir, listener));
    live.watch().map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    fn site(name: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("infinity-bgm-serve-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("sub")).unwrap();
        std::fs::write(
            d.join("index.html"),
            "<html><body><script src=\"player.js?v=abc123\"></script></body></html>",
        )
        .unwrap();
        for f in [
            "player.js",
            "style.css",
            "infinity-bgm.wasm",
            "LICENSES.txt",
            "sub/a.js",
        ] {
            std::fs::write(d.join(f), f).unwrap();
        }
        d
    }

    #[test]
    fn types_paths_version_and_injection() {
        let d = site("unit");
        let get = |t: &str| respond(&d, "GET", t);
        for (p, ct) in [
            ("/player.js?v=1", "text/javascript; charset=utf-8"),
            ("/style.css", "text/css; charset=utf-8"),
            ("/infinity-bgm.wasm", "application/wasm"),
            ("/LICENSES.txt", "text/plain; charset=utf-8"),
            ("/sub/a.js", "text/javascript; charset=utf-8"),
        ] {
            let (code, t, _) = get(p);
            assert_eq!((code, t), (200, ct), "{p}");
        }
        assert_eq!(get("/player.js").2, b"player.js");
        // パスの外へ出ない
        for p in [
            "/../Cargo.toml",
            "/sub/../index.html",
            "/..",
            "/sub//a.js",
            "/..%2f",
            "/a\\..\\b",
            "/C:/x",
        ] {
            assert_ne!(get(p).0, 200, "{p}");
        }
        assert_eq!(get("/../x").0, 403);
        assert_eq!(get("/nosuch.js").0, 404);
        assert_eq!(respond(&d, "POST", "/").0, 405);
        // 版
        assert_eq!(get("/__version").2, b"abc123");
        // index.html (/ も) にだけ差し込む。版はページの版。ファイルそのものは変えない
        for p in ["/", "/index.html"] {
            let (code, t, body) = get(p);
            let html = String::from_utf8(body).unwrap();
            assert_eq!((code, t), (200, "text/html; charset=utf-8"));
            assert!(html.contains("/__version") && html.contains("\"abc123\""));
            assert!(html.find("infinity-bgm/hot-reload").unwrap() < html.find("</body>").unwrap());
        }
        assert!(
            !std::fs::read_to_string(d.join("index.html"))
                .unwrap()
                .contains("__version")
        );
        assert!(
            !String::from_utf8(get("/player.js").2)
                .unwrap()
                .contains("__version")
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    /// 本物の TCP で 1 往復 (見出しと Content-Type・Content-Length)
    #[test]
    fn over_tcp() {
        let d = site("tcp");
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        std::thread::spawn(move || serve(d, l));
        let mut s = TcpStream::connect(addr).unwrap();
        s.write_all(b"GET /infinity-bgm.wasm HTTP/1.1\r\nHost: x\r\n\r\n")
            .unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        assert!(out.starts_with("HTTP/1.1 200 OK\r\n"), "{out}");
        assert!(out.contains("Content-Type: application/wasm\r\n"));
        assert!(
            out.contains("Content-Length: 17\r\n") && out.ends_with("\r\n\r\ninfinity-bgm.wasm")
        );
    }

    /// 生成物の index.html には開発用サーバとのやり取りが入っていない (ある時だけ見る。cargo xtask web のあと)
    #[test]
    fn built_site_has_no_dev_hooks() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/web-player");
        for f in ["index.html", "player.js", "worker.js"] {
            if let Ok(t) = std::fs::read_to_string(dir.join(f)) {
                assert!(!t.contains("__version") && !t.contains("hot-reload"), "{f}");
            }
        }
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/web-player/web");
        for e in std::fs::read_dir(src).unwrap() {
            let t = std::fs::read_to_string(e.unwrap().path()).unwrap();
            assert!(!t.contains("__version") && !t.contains("sessionStorage"));
        }
    }
}
