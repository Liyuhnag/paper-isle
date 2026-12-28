// Forward assistant text and explicit permission requests. Filter catalog
// metadata and diagnostics so raw configuration and credentials stay native.
use super::{Gate, Options, Permission, Provider, Result};
use serde_json::{json, Value};
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncReadExt, AsyncWrite, AsyncWriteExt};

const LIMIT: usize = 2 * 1024 * 1024;
const PROTOCOL: &str = "未收到有效的 Agent 回复，请检查 CLI 版本或重新登录。";
const DISCONNECTED: &str = "Agent 提前退出，请检查本机登录、网络和 CLI 版本。";

pub fn failure(provider: Provider, message: &str) -> String {
    let lower = message.to_ascii_lowercase();
    let matches = |values: &[&str]| values.iter().any(|v| lower.contains(v));
    if matches(&[
        "invalid model",
        "model not found",
        "unsupported model",
        "model is not supported",
        "reasoning effort",
        "reasoning_effort",
        "invalid effort",
    ]) {
        "当前账号或模型不支持所选配置，请重新选择模型和思考强度。"
    } else if matches(&[
        "401",
        "authenticat",
        "unauthorized",
        "not logged",
        "login",
        "log in",
        "api key",
        "sign in",
        "credentials",
        "token expired",
    ]) {
        match provider {
            Provider::Codex => "Codex 未登录或凭据已失效，请在终端运行 codex login 后重试。",
            Provider::Claude => {
                "Claude Code 未登录或凭据已失效，请在终端运行 claude auth login 后重试。"
            }
        }
    } else if matches(&[
        "rate limit",
        "rate_limit",
        "quota",
        "usage limit",
        "429",
        "credit",
    ]) {
        "Agent 额度不足或请求过于频繁，请检查账户或稍后重试。"
    } else if matches(&["network", "connect", "timed out", "socket", "fetch failed"]) {
        "无法连接模型服务，请检查网络和本机 Agent 配置。"
    } else if matches(&["session", "thread not found", "rollout"]) {
        "无法继续本机对话，请新建对话。"
    } else if matches(&[
        "unknown option",
        "unexpected argument",
        "invalid option",
        "unknown flag",
    ]) {
        "本机 CLI 不支持所需参数，请更新后重试。"
    } else {
        PROTOCOL
    }
    .into()
}

async fn read(stdout: &mut (impl AsyncBufRead + Unpin)) -> Result<Value> {
    let mut line = Vec::new();
    let n = stdout
        .take(LIMIT as u64 + 1)
        .read_until(b'\n', &mut line)
        .await
        .map_err(|_| DISCONNECTED)?;
    if n == 0 {
        return Err(DISCONNECTED.into());
    }
    if n > LIMIT {
        return Err("Agent 输出过长，请缩小引用范围。".into());
    }
    serde_json::from_slice(&line).map_err(|_| PROTOCOL.into())
}

async fn send(stdin: &mut (impl AsyncWrite + Unpin), value: Value) -> Result<()> {
    let mut bytes = value.to_string().into_bytes();
    bytes.push(b'\n');
    stdin
        .write_all(&bytes)
        .await
        .map_err(|_| DISCONNECTED.to_string())
}

fn checked_id(id: &Value) -> Result<String> {
    let s = id.as_str().ok_or(PROTOCOL)?;
    uuid::Uuid::parse_str(s).map_err(|_| PROTOCOL)?;
    Ok(s.to_string())
}

fn answer(id: String, text: String) -> Result<(String, String)> {
    if text.trim().is_empty() || text.len() > LIMIT {
        return Err(PROTOCOL.into());
    }
    Ok((id, text))
}

async fn initialize(stdin: &mut (impl AsyncWrite + Unpin)) -> Result<()> {
    send(
        stdin,
        json!({"method":"initialize","id":1,"params":{
            "clientInfo":{"name":"paper_isle","title":"纸屿","version":env!("CARGO_PKG_VERSION")}
        }}),
    )
    .await
}

fn claude_init() -> Value {
    json!({"type":"control_request","request_id":"paper-isle-init","request":{"subtype":"initialize"}})
}

// Neither handshake starts a model turn. Project paths and configuration
// never enter the catalog, only model identifiers, labels and effort choices.
pub async fn models(
    provider: Provider,
    mut stdin: impl AsyncWrite + Unpin,
    mut stdout: impl AsyncBufRead + Unpin,
) -> Result<Value> {
    let mut list = vec![];
    match provider {
        Provider::Codex => {
            initialize(&mut stdin).await?;
            let mut seq = 1;
            loop {
                let msg = read(&mut stdout).await?;
                if msg["id"] != seq {
                    continue;
                }
                if msg.get("error").is_some() {
                    return Err(failure(provider, &msg["error"].to_string()));
                }
                if seq == 1 {
                    send(&mut stdin, json!({"method":"initialized","params":{}})).await?;
                } else {
                    for m in msg["result"]["data"].as_array().ok_or(PROTOCOL)? {
                        let Some(id) = m["model"].as_str() else {
                            continue;
                        };
                        if m["hidden"] == true {
                            continue;
                        }
                        let efforts: Vec<_> = m["supportedReasoningEfforts"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(|a| a["reasoningEffort"].as_str())
                            .collect();
                        list.push(
                            json!({"id":id,"name":m["displayName"].as_str().unwrap_or(id),
                            "efforts":efforts,"default":m["isDefault"]==true}),
                        );
                    }
                    if !msg["result"]["nextCursor"].is_string() || seq >= 10 {
                        break;
                    }
                }
                seq += 1;
                send(&mut stdin,json!({"method":"model/list","id":seq,"params":{"limit":100,"includeHidden":false,"cursor":msg["result"]["nextCursor"]}})).await?;
            }
        }
        Provider::Claude => {
            send(&mut stdin, claude_init()).await?;
            loop {
                let msg = read(&mut stdout).await?;
                if msg["type"] != "control_response"
                    || msg["response"]["request_id"] != "paper-isle-init"
                {
                    continue;
                }
                for m in msg["response"]["response"]["models"]
                    .as_array()
                    .ok_or(PROTOCOL)?
                {
                    let Some(id) = m["value"].as_str() else {
                        continue;
                    };
                    let efforts: Vec<_> = m["supportedEffortLevels"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str)
                        .collect();
                    list.push(json!({"id":if id=="default"{""}else{id},"name":m["displayName"].as_str().unwrap_or(id),
                        "efforts":efforts,"default":id=="default"}));
                }
                break;
            }
        }
    }
    if list.is_empty() {
        return Err("CLI 没有返回可用模型，请检查登录。".into());
    }
    Ok(Value::Array(list))
}

fn pretty(value: &Value) -> String {
    serde_json::to_string_pretty(value).unwrap_or_default()
}

pub async fn claude(
    mut stdin: impl AsyncWrite + Unpin,
    mut stdout: impl AsyncBufRead + Unpin,
    prompt: &str,
    options: &Options,
    gate: &Gate,
    emit: impl Fn(&str) -> Result<()>,
) -> Result<(String, String)> {
    let mut input = if options.permission.direct() {
        send(&mut stdin, claude_init()).await?;
        loop {
            let init = read(&mut stdout).await?;
            if init["type"] != "control_response"
                || init["response"]["request_id"] != "paper-isle-init"
            {
                continue;
            }
            let mode = &init["response"]["response"]["current_permission_mode"];
            if mode != options.permission.claude()
                && !(matches!(options.permission, Permission::Supervised) && mode == "default")
            {
                return Err("Claude Code 未确认所选权限，请检查本机策略或更换模式。".into());
            }
            break;
        }
        send(
            &mut stdin,
            json!({"type":"user","session_id":"","parent_tool_use_id":null,
            "message":{"role":"user","content":prompt}}),
        )
        .await?;
        Some(stdin)
    } else {
        stdin
            .write_all(prompt.as_bytes())
            .await
            .map_err(|_| DISCONNECTED)?;
        drop(stdin);
        None
    };
    let mut size = 0;
    loop {
        let event = read(&mut stdout).await?;
        if event["parent_tool_use_id"].is_string() {
            continue;
        }
        match event["type"].as_str() {
            Some("control_request") => {
                let request = &event["request"];
                let tool = request["tool_name"].as_str().unwrap_or("未知操作");
                let allow = request["subtype"] == "can_use_tool"
                    && gate
                        .ask(
                            &format!("Claude Code 请求执行 {tool}"),
                            &pretty(&request["input"]),
                        )
                        .await?;
                let decision = if allow {
                    json!({"behavior":"allow","updatedInput":request["input"]})
                } else {
                    json!({"behavior":"deny","message":"用户拒绝了本次操作"})
                };
                send(
                    input.as_mut().ok_or(PROTOCOL)?,
                    json!({"type":"control_response","response":{
                        "subtype":"success","request_id":event["request_id"],"response":decision
                    }}),
                )
                .await?;
            }
            Some("stream_event") if event["event"]["delta"]["type"] == "text_delta" => {
                if let Some(delta) = event["event"]["delta"]["text"].as_str() {
                    size += delta.len();
                    if size > LIMIT {
                        return Err(PROTOCOL.into());
                    }
                    emit(delta)?;
                }
            }
            Some("result") => {
                if event["is_error"] == true || event["subtype"] != "success" {
                    let details = json!([event["result"], event["error"], event["errors"]]);
                    return Err(failure(Provider::Claude, &details.to_string()));
                }
                let id = checked_id(&event["session_id"])?;
                return answer(id, event["result"].as_str().unwrap_or_default().into());
            }
            _ => {}
        }
    }
}

pub async fn codex(
    mut stdin: impl AsyncWrite + Unpin,
    mut stdout: impl AsyncBufRead + Unpin,
    previous: Option<&str>,
    prompt: &str,
    options: &Options,
    gate: &Gate,
    emit: impl Fn(&str) -> Result<()>,
) -> Result<(String, String)> {
    initialize(&mut stdin).await?;
    let mut file_changes = Value::Null;
    let mut thread = String::new();
    let mut turn = String::new();
    let mut message = String::new();
    let mut text = String::new();
    let mut phase = 1;
    loop {
        let event = read(&mut stdout).await?;
        let params = &event["params"];
        if let Some(id) = event.get("id") {
            if let Some(method) = event["method"].as_str() {
                let valid = options.permission.direct()
                    && !thread.is_empty()
                    && params["threadId"] == thread
                    && !turn.is_empty()
                    && params["turnId"] == turn;
                let details = match method {
                    "item/commandExecution/requestApproval" => Some((
                        "Codex 请求执行命令",
                        pretty(&json!({
                        "command":params["command"],"cwd":params["cwd"],"reason":params["reason"],
                        "network":params["networkApprovalContext"]})),
                    )),
                    "item/fileChange/requestApproval" => Some((
                        "Codex 请求修改文件",
                        pretty(&json!({
                            "reason":params["reason"],"grantRoot":params["grantRoot"],
                            "changes":if params["itemId"]==file_changes["id"] {&file_changes["changes"]}else{&Value::Null}
                        })),
                    )),
                    "item/permissions/requestApproval" => {
                        Some(("Codex 请求额外权限", pretty(&params["permissions"])))
                    }
                    _ => None,
                };
                if let Some((title, detail)) = details.filter(|_| valid) {
                    let allowed = gate.ask(title, &detail).await?;
                    let result = if method == "item/permissions/requestApproval" {
                        json!({"permissions":if allowed{params["permissions"].clone()}else{json!({})},"scope":"turn"})
                    } else {
                        json!({"decision":if allowed{"accept"}else{"decline"}})
                    };
                    send(&mut stdin, json!({"id":id,"result":result})).await?;
                } else {
                    send(
                        &mut stdin,
                        json!({"id":id,"error":{"code":-32601,"message":"Unsupported request"}}),
                    )
                    .await?;
                }
                continue;
            }
            if id != phase {
                continue;
            }
            if let Some(error) = event.get("error") {
                return Err(failure(Provider::Codex, &error.to_string()));
            }
            let result = &event["result"];
            match phase {
                1 => {
                    send(&mut stdin, json!({"method":"initialized","params":{}})).await?;
                    send(
                        &mut stdin,
                        json!({"method":"config/read","id":2,"params":{}}),
                    )
                    .await?;
                }
                2 => {
                    // Codex merges nested settings. An empty mcp_servers table alone
                    // would leave the user's configured servers enabled.
                    let mut config = json!({});
                    if let Some(servers) = result["config"]["mcp_servers"].as_object() {
                        for name in servers.keys() {
                            config["mcp_servers"][name] = json!({"enabled":false});
                        }
                    }
                    let mut thread_options = options.thread(config);
                    let method = if let Some(id) = previous {
                        thread_options["threadId"] = json!(id);
                        thread_options["excludeTurns"] = json!(true);
                        "thread/resume"
                    } else {
                        "thread/start"
                    };
                    send(
                        &mut stdin,
                        json!({"method":method,"id":3,"params":thread_options}),
                    )
                    .await?;
                }
                3 => {
                    let (_, kind, policy, reviewer) = options.permission.codex();
                    if result["sandbox"]["type"] != kind
                        || result["approvalPolicy"] != policy
                        || (options.permission.direct()
                            && policy != "never"
                            && result["approvalsReviewer"] != reviewer)
                    {
                        return Err(if options.permission.direct() {
                            "Codex 未确认所选权限，请检查本机策略或更换模式。"
                        } else {
                            "Codex 未确认只读权限，已停止。可复制提示词手动使用。"
                        }
                        .into());
                    }
                    thread = checked_id(&result["thread"]["id"])?;
                    if previous.is_some_and(|id| id != thread) {
                        return Err(PROTOCOL.into());
                    }
                    send(
                        &mut stdin,
                        json!({"method":"turn/start","id":4,"params":options.turn(&thread,prompt)}),
                    )
                    .await?;
                }
                4 => turn = result["turn"]["id"].as_str().ok_or(PROTOCOL)?.into(),
                _ => {}
            }
            phase += 1;
            continue;
        }
        if thread.is_empty() || params["threadId"] != thread {
            continue;
        }
        if !turn.is_empty() && params["turnId"].is_string() && params["turnId"] != turn {
            continue;
        }
        match event["method"].as_str() {
            Some("item/started") if params["item"]["type"] == "fileChange" => {
                file_changes = params["item"].clone();
            }
            Some("item/agentMessage/delta") => {
                let id = params["itemId"].as_str().ok_or(PROTOCOL)?;
                if message != id {
                    if !message.is_empty() {
                        emit("")?;
                    }
                    message = id.into();
                    text.clear();
                }
                let delta = params["delta"].as_str().ok_or(PROTOCOL)?;
                if text.len() + delta.len() > LIMIT {
                    return Err(PROTOCOL.into());
                }
                text.push_str(delta);
                if !delta.is_empty() {
                    emit(delta)?;
                }
            }
            Some("item/completed") if params["item"]["type"] == "agentMessage" => {
                let item = &params["item"];
                message = item["id"].as_str().ok_or(PROTOCOL)?.into();
                text = if item["phase"] == "commentary" {
                    String::new()
                } else {
                    item["text"].as_str().ok_or(PROTOCOL)?.into()
                };
            }
            Some("turn/completed") if !turn.is_empty() && params["turn"]["id"] == turn => {
                if params["turn"]["status"] != "completed" {
                    return Err(failure(
                        Provider::Codex,
                        &params["turn"]["error"].to_string(),
                    ));
                }
                return answer(thread, text);
            }
            Some("error") if params["willRetry"] != true => {
                return Err(failure(Provider::Codex, &params["error"].to_string()));
            }
            _ => {}
        }
    }
}
