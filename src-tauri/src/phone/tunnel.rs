use std::{
    env,
    io::{BufRead, BufReader},
    path::PathBuf,
    process::{Child, Command, Stdio},
    thread,
    time::Duration,
};

use super::{Phase, Shared};

pub(super) struct Tunnel(Child);

impl Drop for Tunnel {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn hostname(line: &str) -> Option<&str> {
    line.split_whitespace().find_map(|word| {
        let name = word
            .strip_prefix("https://")?
            .strip_suffix(".trycloudflare.com")?;
        (name.len() <= 63
            && !name.is_empty()
            && !name.starts_with('-')
            && !name.ends_with('-')
            && name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'))
        .then_some(name)
    })
}

pub(super) fn start(port: u16, state: Shared) -> Result<Tunnel, String> {
    // Finder does not normally include Homebrew in PATH.
    let path = env::var_os("PATH").unwrap_or_default();
    let binary = [
        PathBuf::from("/opt/homebrew/bin"),
        PathBuf::from("/usr/local/bin"),
    ]
    .into_iter()
    .chain(env::split_paths(&path).filter(|p| p.is_absolute()))
    .map(|p| p.join("cloudflared"))
    .find(|p| p.is_file())
    .ok_or("找不到 cloudflared。请在终端运行 brew install cloudflared 后重试。")?;
    let mut child = Command::new(binary)
        .args([
            "tunnel",
            "--config",
            "/dev/null",
            "--no-autoupdate",
            "--url",
        ])
        .arg(format!("http://127.0.0.1:{port}"))
        .env_remove("TUNNEL_TOKEN")
        .env_remove("TUNNEL_TOKEN_FILE")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| "无法启动 cloudflared，请检查安装。")?;
    let stderr = child.stderr.take().unwrap();
    // Drain the pipe for the life of the tunnel. Never forward logs or credentials to the UI.
    let (ready, host) = tokio::sync::oneshot::channel();
    let probe = state.clone();
    tokio::spawn(async move {
        if let Ok(name) = host.await {
            wait_for_public_url(name, probe).await;
        }
    });
    thread::spawn(move || {
        let mut ready = Some(ready);
        let mut name = None;
        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
            if let Some(host) = hostname(&line) {
                name = Some(host.to_owned());
            }
            if line.contains("Registered tunnel connection") {
                if let (Some(host), Some(sender)) = (name.take(), ready.take()) {
                    let _ = sender.send(host);
                }
            }
        }
        let mut session = state.lock().unwrap();
        if !matches!(session.phase, Phase::Off(_)) {
            session.stop("Cloudflare 隧道已断开，请检查网络后重新连接。");
        }
    });
    Ok(Tunnel(child))
}

// Registration precedes DNS and TLS availability. Probe the actual protected route
// without credentials and start the five-minute clock only when it answers.
async fn wait_for_public_url(host: String, state: Shared) {
    let Ok(client) = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(6))
        .build()
    else {
        state.lock().unwrap().stop("无法验证 Cloudflare 连接。");
        return;
    };
    let url = format!("https://{host}.trycloudflare.com/v1/shelf");
    while matches!(state.lock().unwrap().phase, Phase::Starting) {
        if let Ok(response) = client.post(&url).json(&serde_json::json!({})).send().await {
            if response.status() == 401
                && response
                    .headers()
                    .get("cache-control")
                    .is_some_and(|v| v == "no-store")
            {
                let mut session = state.lock().unwrap();
                if matches!(session.phase, Phase::Starting) {
                    session.invite(host);
                }
                return;
            }
        }
        tokio::time::sleep(Duration::from_secs(3)).await;
    }
}

#[cfg(test)]
#[test]
fn accepts_only_quick_tunnel_hostnames() {
    assert_eq!(
        hostname("INF | https://abc-1.trycloudflare.com |"),
        Some("abc-1")
    );
    for line in [
        "https://example.com",
        "https://a.b.trycloudflare.com",
        "http://a.trycloudflare.com",
        "https://evil@a.trycloudflare.com",
        "https://a.trycloudflare.com/path",
    ] {
        assert_eq!(hostname(line), None);
    }
}
