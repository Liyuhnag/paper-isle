use super::*;
use std::cell::RefCell;

#[tokio::test]
#[ignore = "Makes one real, potentially billable request per local CLI"]
async fn local_cli_round_trip() {
    let project = tempfile::tempdir().unwrap();
    let root = project.path().canonicalize().unwrap();
    let mut failures = vec![];
    for provider in [Provider::Codex, Provider::Claude] {
        let dir = tempfile::tempdir().unwrap();
        let program = search_path()
            .into_iter()
            .map(|dir| dir.join(provider.name()))
            .find(|p| executable(p))
            .unwrap();
        let mut child = launch(
            provider,
            &program,
            &root,
            dir.path(),
            None,
            &Options::default(),
        )
        .unwrap();
        let chunks = RefCell::new(Vec::new());
        let result = timeout(
            Duration::from_secs(90),
            exchange(
                provider,
                &mut child,
                None,
                "请只回复 PAPER_ISLE_OK",
                &Options::default(),
                &Gate::default(),
                |s| {
                    chunks.borrow_mut().push(s.to_string());
                    Ok(())
                },
            ),
        )
        .await;
        kill_group(child.id().unwrap());
        child.wait().await.unwrap();
        let ok = match result {
            Ok(Ok((_, text))) => text.trim() == "PAPER_ISLE_OK",
            Ok(Err(reason)) => {
                eprintln!("{reason}");
                false
            }
            Err(_) => {
                eprintln!("timeout");
                false
            }
        };
        eprintln!(
            "{} reply matched: {ok}, stream chunks: {}",
            provider.name(),
            chunks.borrow().len()
        );
        if !ok {
            failures.push(provider.name());
        }
    }
    assert!(failures.is_empty(), "failed: {failures:?}");
}

const ID: &str = "acb88b32-9e02-46d8-a2b3-7342cc95c244";

fn events(messages: &[Value]) -> Vec<u8> {
    messages
        .iter()
        .map(|m| m.to_string() + "\n")
        .collect::<String>()
        .into_bytes()
}

#[tokio::test]
async fn codex_resumes_only_the_requested_thread_and_uses_the_final_answer() {
    let stdout = events(&[
        json!({"id":1,"result":{}}),
        json!({"id":2,"result":{"config":{"mcp_servers":{"test":{"command":"private"}}}}}),
        json!({"id":3,"result":{"thread":{"id":ID},"approvalPolicy":"never","sandbox":{"type":"readOnly"}}}),
        json!({"id":4,"result":{"turn":{"id":"t"}}}),
        json!({"method":"item/commandExecution/requestApproval","id":50,"params":{}}),
        json!({"method":"item/agentMessage/delta","params":{"threadId":"wrong","turnId":"t","itemId":"1","delta":"ignore"}}),
        json!({"method":"item/agentMessage/delta","params":{"threadId":ID,"turnId":"t","itemId":"1","delta":"thinking"}}),
        json!({"method":"item/agentMessage/delta","params":{"threadId":ID,"turnId":"t","itemId":"2","delta":"正文"}}),
        json!({"method":"item/completed","params":{"threadId":ID,"turnId":"t","item":{"type":"agentMessage","id":"2","text":"正文。"}}}),
        json!({"method":"turn/completed","params":{"threadId":ID,"turn":{"id":"t","status":"completed"}}}),
    ]);
    let mut stdin = vec![];
    let streamed = RefCell::new(vec![]);
    let (id, text) = protocol::codex(
        &mut stdin,
        stdout.as_slice(),
        Some(ID),
        "--help\n测试",
        &Options::default(),
        &Gate::default(),
        |s| {
            streamed.borrow_mut().push(s.to_owned());
            Ok(())
        },
    )
    .await
    .unwrap();
    assert_eq!(id, ID);
    assert_eq!(text, "正文。");
    assert_eq!(streamed.into_inner(), ["thinking", "", "正文"]);
    let lines: Vec<Value> = String::from_utf8(stdin)
        .unwrap()
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    assert_eq!(lines[3]["method"], "thread/resume");
    assert_eq!(lines[3]["params"]["threadId"], ID);
    assert_eq!(
        lines[3]["params"]["config"]["mcp_servers"]["test"]["enabled"],
        false
    );
    assert_eq!(lines[4]["params"]["input"][0]["text"], "--help\n测试");
    assert_eq!(lines[5]["id"], 50);
    assert!(lines[5].get("error").is_some());
}

#[tokio::test]
async fn codex_does_not_send_a_prompt_without_read_only_confirmation() {
    let stdout = events(&[
        json!({"id":1,"result":{}}),
        json!({"id":2,"result":{"config":{}}}),
        json!({"id":3,"result":{"thread":{"id":ID},"approvalPolicy":"never","sandbox":{"type":"workspaceWrite"}}}),
    ]);
    let mut stdin = vec![];
    let result = protocol::codex(
        &mut stdin,
        stdout.as_slice(),
        None,
        "稿件",
        &Options::default(),
        &Gate::default(),
        |_| Ok(()),
    )
    .await;
    assert!(result.unwrap_err().contains("只读"));
    assert!(!String::from_utf8(stdin).unwrap().contains("稿件"));
}

#[tokio::test]
async fn claude_sends_stdin_only_and_never_applies_an_incomplete_or_failed_result() {
    let mut stdin = vec![];
    let stdout = events(&[
        json!({"type":"stream_event","event":{"delta":{"type":"thinking_delta","thinking":"hidden"}}}),
        json!({"type":"stream_event","event":{"delta":{"type":"text_delta","text":"片段"}}}),
        json!({"type":"result","subtype":"success","session_id":ID,"is_error":false,"result":"片段。"}),
    ]);
    let (id, reply) = protocol::claude(
        &mut stdin,
        stdout.as_slice(),
        "--help\n单引号'",
        &Options::default(),
        &Gate::default(),
        |s| {
            assert_eq!(s, "片段");
            Ok(())
        },
    )
    .await
    .unwrap();
    assert_eq!(String::from_utf8(stdin).unwrap(), "--help\n单引号'");
    assert_eq!(id, ID);
    assert_eq!(reply, "片段。");
    assert!(
        Provider::Claude
            .args(Some(ID), &Options::default())
            .ends_with(&["--resume", ID])
    );
    for line in [
        r#"{"type":"result","is_error":true,"result":"Not logged in secret"}"#,
        r#"{"type":"assistant"}"#,
        "invalid",
    ] {
        let err = protocol::claude(
            Vec::new(),
            line.as_bytes(),
            "test",
            &Options::default(),
            &Gate::default(),
            |_| Ok(()),
        )
        .await
        .unwrap_err();
        assert!(!err.contains("secret"));
        if line.contains("logged") {
            assert!(err.contains("claude auth login"));
        }
    }
}

#[cfg(target_os = "macos")]
#[tokio::test]
async fn project_is_inaccessible_even_to_a_cli_subprocess() {
    let project = tempfile::tempdir().unwrap();
    let root = project.path().canonicalize().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let doc = root.join("README.md");
    fs::write(&doc, "untouched").unwrap();
    let program = dir.path().join("fake cli");
    fs::write(
        &program,
        format!(
            r#"#!/bin/sh
if /bin/cat '{0}' || /usr/bin/touch '{0}' || /usr/bin/touch '{0}.new'; then exit 1; fi
echo blocked
"#,
            doc.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).unwrap();
    let result = launch(
        Provider::Claude,
        &program,
        &root,
        dir.path(),
        None,
        &Options::default(),
    )
    .unwrap()
    .wait_with_output()
    .await
    .unwrap();
    assert!(result.status.success());
    assert_eq!(result.stdout, b"blocked\n");
    assert_eq!(fs::read_to_string(doc).unwrap(), "untouched");
}

#[tokio::test]
#[ignore = "Makes one billable project-editing request per local CLI in two empty temporary directories"]
async fn local_cli_write_file() {
    let mut failures = vec![];
    for provider in [Provider::Codex, Provider::Claude] {
        let project = tempfile::tempdir().unwrap();
        let root = project.path().canonicalize().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let program = search_path()
            .into_iter()
            .map(|dir| dir.join(provider.name()))
            .find(|p| executable(p))
            .unwrap();
        let options = Options {
            model: Some(
                match provider {
                    Provider::Codex => "gpt-6.3-astra",
                    Provider::Claude => "sonnet",
                }
                .into(),
            ),
            effort: Some("low".into()),
            permission: Permission::Edits,
        };
        let mut child = launch(provider, &program, &root, dir.path(), None, &options).unwrap();
        let result=timeout(Duration::from_secs(120),exchange(provider,&mut child,None,
          "在当前空白工作目录中直接用文件编辑工具创建 paper-isle-test.md，文件内容仅一行 PAPER_ISLE_WRITE_OK。不要读写其他文件，不要执行命令。完成后只回复 OK。",
          &options,&Gate::default(),|_|Ok(()))).await;
        kill_group(child.id().unwrap());
        child.wait().await.unwrap();
        let text = fs::read_to_string(root.join("paper-isle-test.md")).unwrap_or_default();
        let wrote = text.trim() == "PAPER_ISLE_WRITE_OK";
        let answered = match result {
            Ok(Ok(_)) => true,
            Ok(Err(reason)) => {
                eprintln!("{reason}");
                false
            }
            Err(_) => {
                eprintln!("timeout");
                false
            }
        };
        eprintln!(
            "{} file content matched: {wrote}, turn completed: {answered}",
            provider.name()
        );
        if !wrote || !answered {
            failures.push(provider.name());
        }
    }
    assert!(failures.is_empty(), "failed: {failures:?}");
}

#[tokio::test]
async fn catalog_follows_pages_and_exposes_only_model_metadata() {
    let stdout = events(&[
        json!({"id":1,"result":{}}),
        json!({"id":2,"result":{"data":[{"model":"a","displayName":"A","supportedReasoningEfforts":[{"reasoningEffort":"high"}]}],"nextCursor":"more"}}),
        json!({"id":3,"result":{"data":[{"model":"b","displayName":"B","hidden":true},{"model":"c","displayName":"C"}]}}),
    ]);
    let mut stdin = vec![];
    let list = protocol::models(Provider::Codex, &mut stdin, stdout.as_slice())
        .await
        .unwrap();
    assert_eq!(list.as_array().unwrap().len(), 2);
    assert_eq!(list[0]["efforts"], json!(["high"]));
    assert!(String::from_utf8(stdin).unwrap().contains("more"));
    let stdout = events(&[
        json!({"type":"control_response","response":{"request_id":"paper-isle-init","response":{
            "account":"private","models":[{"value":"sonnet","displayName":"Sonnet","supportedEffortLevels":["low","max"]}]}}}),
    ]);
    let list = protocol::models(Provider::Claude, Vec::new(), stdout.as_slice())
        .await
        .unwrap();
    assert!(!list.to_string().contains("private"));
    assert_eq!(list[0]["id"], "sonnet");
    assert_eq!(list[0]["efforts"], json!(["low", "max"]));
}

#[tokio::test]
async fn supervised_codex_waits_for_a_single_decision_and_forwards_options() {
    let stdout = events(&[
        json!({"id":1,"result":{}}),
        json!({"id":2,"result":{"config":{}}}),
        json!({"id":3,"result":{"thread":{"id":ID},"approvalPolicy":"on-request","approvalsReviewer":"user","sandbox":{"type":"readOnly"}}}),
        json!({"id":4,"result":{"turn":{"id":"t"}}}),
        json!({"method":"item/commandExecution/requestApproval","id":8,"params":{"threadId":ID,"turnId":"t","command":"example"}}),
        json!({"method":"item/completed","params":{"threadId":ID,"turnId":"t","item":{"type":"agentMessage","id":"2","text":"rejected"}}}),
        json!({"method":"turn/completed","params":{"threadId":ID,"turn":{"id":"t","status":"completed"}}}),
    ]);
    let mut stdin = vec![];
    let options = Options {
        model: Some("model-a".into()),
        effort: Some("high".into()),
        permission: Permission::Supervised,
    };
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let gate = Gate {
        stream: Some(tx),
        ..Gate::default()
    };
    let (result, ()) = tokio::join!(
        protocol::codex(
            &mut stdin,
            stdout.as_slice(),
            None,
            "hello",
            &options,
            &gate,
            |_| Ok(())
        ),
        async {
            timeout(Duration::from_secs(2), rx.recv())
                .await
                .unwrap()
                .unwrap();
            gate.pending
                .lock()
                .unwrap()
                .take()
                .unwrap()
                .1
                .send(false)
                .unwrap();
        }
    );
    assert_eq!(result.unwrap().1, "rejected");
    let lines: Vec<Value> = String::from_utf8(stdin)
        .unwrap()
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    assert_eq!(lines[3]["params"]["model"], "model-a");
    assert_eq!(lines[4]["params"]["effort"], "high");
    assert_eq!(lines[4]["params"]["sandboxPolicy"]["type"], "readOnly");
    assert_eq!(lines[5], json!({"id":8,"result":{"decision":"decline"}}));
}

#[test]
fn modes_are_explicit_and_unknown_permissions_do_not_elevate() {
    assert!(serde_json::from_value::<Options>(json!({"permission":"invalid"})).is_err());
    assert!(
        serde_json::from_value::<Options>(json!({"model":"--help"}))
            .unwrap()
            .validate()
            .is_err()
    );
    for (permission, claude, codex) in [
        (Permission::Review, "dontAsk", "readOnly"),
        (Permission::Supervised, "manual", "readOnly"),
        (Permission::Edits, "acceptEdits", "workspaceWrite"),
        (Permission::Auto, "auto", "workspaceWrite"),
        (Permission::Full, "bypassPermissions", "dangerFullAccess"),
    ] {
        let options = Options {
            permission,
            ..Options::default()
        };
        assert_eq!(options.turn("id", "text")["sandboxPolicy"]["type"], codex);
        let args = Provider::Claude.args(None, &options);
        assert!(
            args.windows(2)
                .any(|values| values == ["--permission-mode", claude])
        );
        assert_eq!(
            args.contains(&"--permission-prompt-tool"),
            permission.direct()
        );
    }
}

#[tokio::test]
#[ignore = "Reads both locally installed CLI catalogs without sending any model prompt"]
async fn installed_cli_catalogs() {
    for provider in [Provider::Codex, Provider::Claude] {
        let program = search_path()
            .into_iter()
            .map(|dir| dir.join(provider.name()))
            .find(|p| executable(p))
            .unwrap();
        let result = read_catalog(program, provider).await.unwrap();
        let models = result.as_array().unwrap();
        assert!(
            models
                .iter()
                .any(|item| !item["efforts"].as_array().unwrap().is_empty())
        );
        eprintln!("{}: {} models", provider.name(), models.len());
    }
}
