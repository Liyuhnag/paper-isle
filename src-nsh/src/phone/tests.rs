use super::*;
use reqwest::Client;

fn invited() -> Shared {
    let mut session = Session::new(Phase::Starting);
    session.invite("sample-island".into());
    Arc::new(Mutex::new(session))
}

#[tokio::test]
async fn one_device_requires_local_approval_and_can_only_read_the_shared_copy() {
    let state = invited();
    let code = state.lock().unwrap().status()["code"]
        .as_str()
        .unwrap()
        .to_string();
    let pin = code.split_once('.').unwrap().1;
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let app = router(state.clone());
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let client = Client::builder().no_proxy().build().unwrap();
    let device = Uuid::new_v4().to_string();
    let other = Uuid::new_v4().to_string();
    let post = |path: &str, token: &str, body: Value| {
        client
            .post(format!("{url}/v1/{path}"))
            .bearer_auth(token)
            .json(&body)
            .send()
    };
    let read = |token: &str| post("shelf", token, json!({}));
    let claim = |token: &str| post("pair", token, json!({"pin":pin}));
    assert_eq!(read(&device).await.unwrap().status(), 401);
    assert_eq!(claim("bad").await.unwrap().status(), 401);
    let reply = claim(&device).await.unwrap();
    assert_eq!(reply.headers()["cache-control"], "no-store");
    let result = reply.json::<Value>().await.unwrap();
    let check = result["check"].as_str().unwrap();
    assert_eq!(check.len(), 4);
    assert_eq!(claim(&other).await.unwrap().status(), 410);
    assert_eq!(read(&device).await.unwrap().status(), 202);
    assert_eq!(read(&other).await.unwrap().status(), 401);
    {
        let mut s = state.lock().unwrap();
        assert!(s.share(None).is_err());
        assert!(s.approve("wrong").is_err());
        assert_eq!(s.status()["check"], check);
        s.approve(check).unwrap();
        assert!(s.approve(check).is_err());
        s.expires = Instant::now();
        assert_eq!(s.status()["phase"], "paired");
        assert!(!s.status().to_string().contains(&device));
    }
    let book =
        || async { read(&device).await.unwrap().json::<Value>().await.unwrap()["book"].clone() };
    assert!(book().await.is_null());
    state
        .lock()
        .unwrap()
        .share(Some(Draft {
            title: "游记.md".into(),
            text: "# 昨天".into(),
        }))
        .unwrap();
    assert_eq!(read(&other).await.unwrap().status(), 401);
    assert_eq!(
        post("shelf", &device, json!({"path":"notes.md"}))
            .await
            .unwrap()
            .status(),
        422
    );
    assert_eq!(
        post("agent", &device, json!({})).await.unwrap().status(),
        404
    );
    let copy = book().await;
    assert_eq!(copy["text"], "# 昨天");
    assert_eq!(
        post("shelf", &device, json!({"known":copy["id"]}))
            .await
            .unwrap()
            .status(),
        204
    );
    state.lock().unwrap().share(None).unwrap();
    assert!(book().await.is_null());
    assert_eq!(
        post("leave", &other, json!({})).await.unwrap().status(),
        401
    );
    assert_eq!(
        post("leave", &device, json!({})).await.unwrap().status(),
        204
    );
    assert_eq!(read(&device).await.unwrap().status(), 401);
    server.abort();
}

#[tokio::test]
async fn local_revocation_and_phone_cancellation_invalidate_the_session() {
    let state = invited();
    let device = Uuid::new_v4();
    let mut headers = HeaderMap::new();
    headers.insert(
        header::AUTHORIZATION,
        format!("Bearer {device}").parse().unwrap(),
    );
    let request = || {
        shelf(
            State(state.clone()),
            headers.clone(),
            Json(Refresh { known: None }),
        )
    };
    state.lock().unwrap().phase = Phase::Confirm {
        token: device,
        check: "9999".into(),
    };
    assert_eq!(
        leave(State(state.clone()), headers.clone()).await.unwrap(),
        204
    );
    assert!(state.lock().unwrap().approve("9999").is_err());
    state.lock().unwrap().phase = Phase::Confirm {
        token: device,
        check: "8888".into(),
    };
    state.lock().unwrap().approve("8888").unwrap();
    assert!(
        state
            .lock()
            .unwrap()
            .share(Some(Draft {
                title: "a.md".into(),
                text: "x".repeat(1024 * 1024 + 1)
            }))
            .is_err()
    );
    state.lock().unwrap().stop("");
    assert_eq!(request().await.unwrap_err(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn cannot_approve_expired_or_exhausted_codes() {
    let mut headers = HeaderMap::new();
    headers.insert(
        header::AUTHORIZATION,
        format!("Bearer {}", Uuid::new_v4()).parse().unwrap(),
    );
    let state = invited();
    let attempt = |pin: &str| {
        pair(
            State(state.clone()),
            headers.clone(),
            Json(Pair { pin: pin.into() }),
        )
    };
    for _ in 0..5 {
        assert_eq!(attempt("invalid").await.unwrap_err(), StatusCode::FORBIDDEN);
    }
    assert_eq!(state.lock().unwrap().status()["phase"], "off");
    assert_eq!(attempt("invalid").await.unwrap_err(), StatusCode::GONE);
    let mut s = state.lock().unwrap();
    s.phase = Phase::Confirm {
        token: Uuid::new_v4(),
        check: "0123".into(),
    };
    s.expires = Instant::now();
    assert!(s.approve("0123").is_err());
    assert_eq!(s.status()["phase"], "off");
}

// Opt-in. This creates a temporary public URL for the isolated test server.
async fn start_tunnel() -> (Bridge, String) {
    let bridge = Bridge::default();
    bridge.start().await.unwrap();
    let state = bridge.current();
    let code = loop {
        let status = state.lock().unwrap().status();
        match status["phase"].as_str() {
            Some("starting") => tokio::time::sleep(Duration::from_millis(250)).await,
            Some("invite") => break status["code"].as_str().unwrap().to_string(),
            _ => panic!("Tunnel did not start: {}", status["message"]),
        }
    };
    (bridge, code)
}

#[tokio::test]
#[ignore = "requires cloudflared and Internet access"]
async fn quick_tunnel_round_trip() {
    let (bridge, code) = start_tunnel().await;
    let state = bridge.current();
    let (host, pin) = code.split_once('.').unwrap();
    let token = Uuid::new_v4().to_string();
    let client = Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(10))
        .build()
        .unwrap();
    let request = |path: &str| {
        client
            .post(format!("https://{host}.trycloudflare.com/v1/{path}"))
            .bearer_auth(&token)
    };
    let mut success = false;
    for _ in 0..8 {
        tokio::time::sleep(Duration::from_secs(2)).await;
        let Ok(response) = request("pair").json(&json!({"pin":pin})).send().await else {
            continue;
        };
        if response.status() == 200 {
            let check = response.json::<Value>().await.unwrap();
            let mut s = state.lock().unwrap();
            s.approve(check["check"].as_str().unwrap()).unwrap();
            s.share(Some(Draft {
                title: "Demo.md".into(),
                text: "# Test".into(),
            }))
            .unwrap();
            success = true;
            break;
        }
    }
    assert!(success, "Quick Tunnel did not accept the test request");
    let result = request("shelf")
        .json(&json!({}))
        .send()
        .await
        .unwrap()
        .json::<Value>()
        .await
        .unwrap();
    bridge.stop();
    assert_eq!(result["book"]["text"], "# Test");
}

// Run only against a simulator provisioned for this test. No user projects are opened.
#[tokio::test]
#[ignore = "requires a built iPhone simulator test bundle and a real Quick Tunnel"]
async fn iphone_simulator_round_trip() {
    let id = std::env::var("PAPER_ISLE_SIMULATOR")
        .expect("set PAPER_ISLE_SIMULATOR to a simulator UDID");
    let (bridge, code) = start_tunnel().await;
    let state = bridge.current();
    let mut runner = tokio::process::Command::new("xcodebuild")
        .current_dir("../ios")
        .args([
            "-project",
            "PaperIsle.xcodeproj",
            "-scheme",
            "PaperIsle",
            "-destination",
        ])
        .arg(format!("platform=iOS Simulator,id={id}"))
        .args([
            "-derivedDataPath",
            "build",
            "-parallel-testing-enabled",
            "NO",
            "-only-testing:PaperIsleUITests/PairingTests/testCloudflarePairing",
            "test-without-building",
        ])
        .env("TEST_RUNNER_PAPER_ISLE_CODE", code)
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let mut approved = false;
    let deadline = tokio::time::sleep(Duration::from_secs(210));
    tokio::pin!(deadline);
    loop {
        tokio::select! {
            result = runner.wait() => {
                assert!(result.unwrap().success() && approved);
                assert!(matches!(state.lock().unwrap().phase, Phase::Off("iPhone 已断开连接。")));
                break;
            },
            _ = &mut deadline => panic!("Simulator timed out"),
            _ = tokio::time::sleep(Duration::from_millis(500)), if !approved => {
                let status = state.lock().unwrap().status();
                if let Some(check) = status["check"].as_str() {
                    // Give the UI test time to observe the verification screen.
                    tokio::time::sleep(Duration::from_secs(4)).await;
                    let mut session = state.lock().unwrap();
                    session.approve(check).unwrap();
                    session.share(Some(Draft {title:"湖畔.md".into(), text:"# 湖畔\n\n湖面很静。".into()})).unwrap();
                    approved = true;
                }
            }
        }
    }
    bridge.stop();
}
