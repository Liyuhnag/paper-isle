use super::{Provider, Result};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Clone, Copy, Default, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Permission {
    #[default]
    Review,
    Supervised,
    Edits,
    Auto,
    Full,
}

#[derive(Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Options {
    pub model: Option<String>,
    pub effort: Option<String>,
    pub permission: Permission,
}

impl Permission {
    pub fn direct(self) -> bool {
        self != Self::Review
    }

    pub fn claude(self) -> &'static str {
        match self {
            Self::Review => "dontAsk",
            Self::Supervised => "manual",
            Self::Edits => "acceptEdits",
            Self::Auto => "auto",
            Self::Full => "bypassPermissions",
        }
    }
    pub fn codex(self) -> (&'static str, &'static str, &'static str, &'static str) {
        match self {
            Self::Review => ("read-only", "readOnly", "never", "user"),
            Self::Supervised => ("read-only", "readOnly", "on-request", "user"),
            Self::Edits => ("workspace-write", "workspaceWrite", "on-request", "user"),
            Self::Auto => (
                "workspace-write",
                "workspaceWrite",
                "on-request",
                "auto_review",
            ),
            Self::Full => ("danger-full-access", "dangerFullAccess", "never", "user"),
        }
    }
}

impl Options {
    pub fn validate(&self) -> Result<()> {
        for value in [self.model.as_deref(), self.effort.as_deref()]
            .into_iter()
            .flatten()
        {
            if value.is_empty()
                || value.len() > 240
                || value.starts_with('-')
                || value.chars().any(|c| c.is_control() || c.is_whitespace())
            {
                return Err("无效的模型或思考强度，请重新选择。".into());
            }
        }
        Ok(())
    }

    pub fn thread(&self, mut config: Value) -> Value {
        let (sandbox, _, policy, reviewer) = self.permission.codex();
        if let Some(effort) = &self.effort {
            config["model_reasoning_effort"] = json!(effort);
        }
        json!({"model":self.model,"sandbox":sandbox,"approvalPolicy":policy,"approvalsReviewer":reviewer,"config":config})
    }

    pub fn turn(&self, thread: &str, prompt: &str) -> Value {
        let (_, kind, policy, reviewer) = self.permission.codex();
        let sandbox = match kind {
            "workspaceWrite" => json!({"type":kind,"writableRoots":[],"networkAccess":false,
                 "excludeTmpdirEnvVar":false,"excludeSlashTmp":false}),
            "dangerFullAccess" => json!({"type":kind}),
            _ => json!({"type":"readOnly","networkAccess":false}),
        };
        json!({"threadId":thread, "input":[{"type":"text","text":prompt,"text_elements":[]}],
            "approvalPolicy":policy,"approvalsReviewer":reviewer,"sandboxPolicy":sandbox,
            "model":self.model,"effort":self.effort})
    }
}

impl Provider {
    pub fn args<'a>(self, session: Option<&'a str>, options: &'a Options) -> Vec<&'a str> {
        let permission = options.permission;
        match self {
            Self::Codex => {
                let mut args = vec![
                    "app-server",
                    "-c",
                    "features.hooks=false",
                    "-c",
                    "features.apps=false",
                    "-c",
                    "features.plugins=false",
                    "-c",
                    "web_search=\"disabled\"",
                ];
                if !permission.direct() {
                    args.extend(["-c", "features.shell_tool=false"]);
                }
                args
            }
            Self::Claude => {
                let mut args = vec![
                    "-p",
                    "--output-format",
                    "stream-json",
                    "--verbose",
                    "--include-partial-messages",
                    "--permission-mode",
                    permission.claude(),
                    "--strict-mcp-config",
                    "--disable-slash-commands",
                    "--setting-sources",
                    "user",
                    "--settings",
                    r#"{"disableAllHooks":true}"#,
                ];
                if permission.direct() {
                    args.extend([
                        "--input-format",
                        "stream-json",
                        "--permission-prompt-tool",
                        "stdio",
                        "--tools",
                        "Read,Glob,Grep,Edit,Write,NotebookEdit,Bash",
                    ]);
                } else {
                    args.extend(["--tools", ""]);
                }
                if let Some(model) = options.model.as_deref() {
                    args.extend(["--model", model]);
                }
                if let Some(effort) = options.effort.as_deref() {
                    args.extend(["--effort", effort]);
                }
                if let Some(id) = session {
                    args.extend(["--resume", id]);
                }
                args
            }
        }
    }
}
