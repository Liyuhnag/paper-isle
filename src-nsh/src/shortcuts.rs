// The settings list, search, editor menu and Agent suggestions share one
// catalogue. A user alias is independent of both English keywords and pinyin.
use crate::{model::Preferences, workspace::Ui};
use pinyin::ToPinyin;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    sync::LazyLock,
};
use unicode_normalization::UnicodeNormalization;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum Kind {
    Markdown,
    Ai,
}
use Kind::*;
impl Kind {
    pub fn index(self) -> usize {
        if self == Ai { 1 } else { 0 }
    }
    pub fn key(self, name: &str) -> String {
        format!("{}/{}", if self == Ai { "ai" } else { "markdown" }, name)
    }
    pub fn section(self) -> usize {
        self.index() + 5
    }
    pub fn title(self) -> &'static str {
        if self == Ai {
            "AI 助手"
        } else {
            "Markdown 语法"
        }
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Custom {
    pub kind: Kind,
    pub title: String,
    pub content: String,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub triggers: [String; 2],
    pub instant: [bool; 2],
    pub assigned: HashMap<String, String>,
    pub hidden: HashSet<String>,
    pub prompts: HashMap<String, String>,
    pub custom: Vec<Custom>,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            triggers: ["/".into(), "@".into()],
            instant: [false; 2],
            assigned: HashMap::new(),
            hidden: HashSet::new(),
            prompts: HashMap::new(),
            custom: Vec::new(),
        }
    }
}

pub const AI: [(&str, &str, &str, &str); 6] = [
    ("询问 Agent", "ask", "Sparkles", ""),
    (
        "润色文字",
        "rs",
        "WandSparkles",
        "润色文字，保留原意，让表达更自然流畅。",
    ),
    (
        "总结笔记",
        "zj",
        "ListFilter",
        "总结笔记的主要内容，提炼关键信息。",
    ),
    (
        "继续写作",
        "xx",
        "PenLine",
        "沿用当前的语气和风格，续写下一段。",
    ),
    (
        "解释文件结构",
        "js",
        "ListFilter",
        "请解释文件结构和各部分的用途。",
    ),
    (
        "检查格式",
        "jc",
        "SquareCheckBig",
        "请检查文件格式，指出可能有误的行并给出修改建议。",
    ),
];
// A command's title, default alias, icon, hint, keywords and insertion
// template travel together, in the order used by the editor's menu.
#[derive(Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    Prefix,
    Insert,
    Multiline,
    Divider,
    Image,
    Inline,
    Link,
    Highlight,
    Footnote,
    Callout,
}
use Action::*;
struct MarkdownCommand {
    action: Action,
    title: &'static str,
    alias: &'static str,
    icon: &'static str,
    hint: &'static str,
    keywords: &'static str,
    template: &'static str,
}
const fn md(
    action: Action,
    title: &'static str,
    alias: &'static str,
    icon: &'static str,
    hint: &'static str,
    keywords: &'static str,
    template: &'static str,
) -> MarkdownCommand {
    MarkdownCommand {
        action,
        title,
        alias,
        icon,
        hint,
        keywords,
        template,
    }
}
const MARKDOWN: [MarkdownCommand; 23] = [
    md(
        Prefix,
        "一级标题",
        "1",
        "Heading1",
        "#",
        "h1 heading1 标题1",
        "# ",
    ),
    md(
        Prefix,
        "二级标题",
        "2",
        "Heading2",
        "##",
        "h2 heading2 标题2",
        "## ",
    ),
    md(
        Prefix,
        "三级标题",
        "3",
        "Heading3",
        "###",
        "h3 heading3 标题3",
        "### ",
    ),
    md(Prefix, "无序列表", "", "List", "-", "ul bullet list", "- "),
    md(
        Prefix,
        "有序列表",
        "",
        "ListOrdered",
        "1.",
        "ol numbered list",
        "1. ",
    ),
    md(
        Prefix,
        "任务清单",
        "",
        "SquareCheckBig",
        "- [ ]",
        "todo task checkbox 待办 勾选",
        "- [ ] ",
    ),
    md(Prefix, "引用", "", "Quote", ">", "quote blockquote", "> "),
    md(
        Multiline,
        "代码块",
        "",
        "SquareCode",
        "```",
        "code block fence",
        "```\n${1:}\n```",
    ),
    md(
        Multiline,
        "表格",
        "",
        "Table2",
        "| … |",
        "table",
        "| ${1:标题一} | 标题二 |\n| --- | --- |\n| 内容 | 内容 |",
    ),
    md(
        Divider,
        "分割线",
        "",
        "Minus",
        "---",
        "divider hr 分隔线",
        "---\n\n",
    ),
    md(
        Link,
        "链接",
        "",
        "Link2",
        "[]()",
        "link url",
        "[${1:链接文字}](https://)",
    ),
    md(
        Image,
        "图片",
        "",
        "Image",
        "![]()",
        "image photo",
        "![${1:图片说明}](图片路径)",
    ),
    md(
        Insert,
        "加粗",
        "",
        "Bold",
        "** **",
        "bold strong",
        "**${1:文字}**",
    ),
    md(
        Insert,
        "斜体",
        "",
        "Italic",
        "* *",
        "italic emphasis",
        "*${1:文字}*",
    ),
    md(
        Insert,
        "删除线",
        "",
        "Strikethrough",
        "~~ ~~",
        "strike",
        "~~${1:文字}~~",
    ),
    md(
        Inline,
        "行内代码",
        "",
        "Code2",
        "` `",
        "inline code",
        "`${1:代码}`",
    ),
    md(
        Highlight,
        "高亮",
        "",
        "Highlighter",
        "== ==",
        "highlight mark 荧光笔",
        "==${1:文字}==",
    ),
    md(
        Footnote,
        "插入脚注",
        "",
        "NotebookPen",
        "[^1]",
        "footnote note 注释",
        "[^${1:1}]",
    ),
    md(
        Callout,
        "提示块",
        "",
        "CircleAlert",
        "> [!TIP]",
        "callout alert note tip important warning caution 备注 技巧 重要 警告 慎重",
        "> [!TIP]\n> ${1:内容}",
    ),
    md(Prefix, "正文", "", "Text", "", "paragraph text normal", ""),
    md(
        Prefix,
        "四级标题",
        "4",
        "Heading4",
        "####",
        "h4 heading4 标题4",
        "#### ",
    ),
    md(
        Prefix,
        "五级标题",
        "5",
        "Heading5",
        "#####",
        "h5 heading5 标题5",
        "##### ",
    ),
    md(
        Prefix,
        "六级标题",
        "6",
        "Heading6",
        "######",
        "h6 heading6 标题6",
        "###### ",
    ),
];
const AI_KEYS: [&str; 6] = [
    "agent ai ask chat 提问 对话 助手",
    "agent ai polish rewrite 改写",
    "agent ai summary summarize 摘要",
    "agent ai continue write 续写",
    "agent ai explain structure 解释",
    "agent ai check 检查",
];

#[derive(Clone)]
pub struct Command {
    pub kind: Kind,
    pub index: Option<usize>,
    pub name: String,
    pub alias: String,
    pub enabled: bool,
    pub content: String,
    pub icon: &'static str,
    pub hint: &'static str,
    keywords: &'static str,
}
impl Command {
    pub fn action(&self) -> Action {
        match (self.kind, self.index) {
            (Markdown, Some(i)) => MARKDOWN[i].action,
            _ => Insert,
        }
    }
    pub fn source_only(&self) -> bool {
        self.kind == Ai && matches!(self.index, Some(4 | 5))
    }
    pub fn matches(&self, query: &str, pinyin: bool) -> bool {
        if query.is_empty() || self.alias.starts_with(query) {
            return true;
        }
        if query.chars().all(|c| c.is_ascii_digit()) {
            return false;
        }
        self.hint.starts_with(query)
            || matches_text(&self.name, query, pinyin)
            || self
                .keywords
                .split_whitespace()
                .any(|term| term.starts_with(query) || (pinyin && pinyin_matches(term, query)))
            || (self.kind == Markdown
                && self.hint.starts_with('#')
                && pinyin
                && format!("bt{}", self.hint.len()).starts_with(query))
            || (self.action() == Inline
                && pinyin
                && ["hangneidaima", "hndm"]
                    .iter()
                    .any(|s| s.starts_with(query)))
    }
}

pub fn normalize(value: &str) -> String {
    value.nfkc().collect::<String>().trim().to_lowercase()
}
pub fn symbol(value: &str) -> Option<String> {
    static VALID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[\p{P}\p{S}]$").unwrap());
    let s = normalize(value);
    (s.encode_utf16().count() == 1 && VALID.is_match(&s)).then_some(s)
}
pub fn matches_text(text: &str, query: &str, pinyin: bool) -> bool {
    text.to_lowercase().replace(' ', "").contains(query) || (pinyin && pinyin_matches(text, query))
}
fn pinyin_matches(text: &str, query: &str) -> bool {
    if query.is_empty() || query.len() > 256 || !query.bytes().all(|c| c.is_ascii_alphanumeric()) {
        return false;
    }
    let mut offsets = vec![false; query.len() + 1];
    for c in text.chars() {
        let lower = c.to_ascii_lowercase().to_string();
        let syllable = c.to_pinyin().map_or(lower.as_str(), |v| v.plain());
        offsets[0] = true;
        let mut next = vec![false; query.len() + 1];
        for (i, &ok) in offsets.iter().enumerate().take(query.len()) {
            if !ok {
                continue;
            }
            let rest = &query[i..];
            if syllable.starts_with(rest) {
                return true;
            }
            if rest.as_bytes().first() == syllable.as_bytes().first() {
                next[i + 1] = true;
            }
            if rest.starts_with(syllable) {
                next[i + syllable.len()] = true;
            }
        }
        offsets = next;
    }
    false
}

impl Config {
    pub fn trigger(&self, kind: Kind) -> &str {
        &self.triggers[kind.index()]
    }
    pub fn set_trigger(&mut self, kind: Kind, key: &str) -> bool {
        let Some(value) = symbol(key) else {
            return false;
        };
        let i = kind.index();
        if value == self.triggers[1 - i] {
            self.triggers.swap(0, 1)
        } else {
            self.triggers[i] = value
        }
        true
    }
    pub fn reset(&mut self) {
        let custom = std::mem::take(&mut self.custom);
        *self = Self {
            custom,
            ..Self::default()
        }
    }
    pub fn is_default(&self) -> bool {
        self.triggers == ["/", "@"]
            && self.instant == [false, false]
            && self.assigned.is_empty()
            && self.prompts.is_empty()
            && self.hidden.is_empty()
    }
    pub fn prompt(&self, title: &str, selected: bool) -> String {
        if let Some(s) = self.prompts.get(title) {
            return s.clone();
        }
        if let Some(c) = self
            .custom
            .iter()
            .find(|c| c.kind == Ai && c.title == title)
        {
            return c.content.clone();
        }
        if selected {
            match title {
                "总结笔记" => return "总结所选文字，提炼关键信息。".into(),
                "解释文件结构" => return "请解释所选内容及其用途。".into(),
                "检查格式" => return "请检查所选内容的格式。".into(),
                _ => (),
            }
        }
        AI.iter()
            .find(|a| a.0 == title)
            .map_or_else(|| format!("请{title}。"), |a| a.3.to_owned())
    }
    pub fn entries(&self, kind: Kind) -> Vec<Command> {
        let mut rows = vec![];
        let mut add =
            |name: &str, index: Option<usize>, alias: &str, content: &str, icon, hint, keywords| {
                let key = kind.key(name);
                rows.push(Command {
                    kind,
                    index,
                    name: name.to_owned(),
                    enabled: !self.hidden.contains(&key),
                    alias: self
                        .assigned
                        .get(&key)
                        .cloned()
                        .unwrap_or_else(|| alias.to_owned()),
                    content: content.to_owned(),
                    icon,
                    hint,
                    keywords,
                });
            };
        match kind {
            Markdown => {
                for (i, c) in MARKDOWN.iter().enumerate() {
                    add(
                        c.title,
                        Some(i),
                        c.alias,
                        c.template,
                        c.icon,
                        c.hint,
                        c.keywords,
                    )
                }
            }
            Ai => {
                for (i, &(name, alias, icon, _)) in AI.iter().enumerate() {
                    add(
                        name,
                        Some(i),
                        alias,
                        &self.prompt(name, false),
                        icon,
                        "",
                        AI_KEYS[i],
                    )
                }
            }
        }
        for c in self.custom.iter().filter(|c| c.kind == kind) {
            add(
                &c.title,
                None,
                "",
                &c.content,
                if kind == Markdown {
                    "TextQuote"
                } else {
                    "Sparkles"
                },
                "",
                "",
            )
        }
        rows
    }
    pub fn check_alias(&self, kind: Kind, title: &str, value: &str) -> Result<(), String> {
        if value.is_empty() {
            return Ok(());
        }
        static VALID: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"^[\p{L}\p{N}]{1,16}$").unwrap());
        if !VALID.is_match(value) {
            return Err("请用 1 至 16 个字母、数字或汉字".into());
        }
        if let Some(row) = self
            .entries(kind)
            .iter()
            .find(|c| c.name != title && c.alias == value)
        {
            return Err(format!("「{}」已使用此简写", row.name));
        }
        Ok(())
    }
    pub fn remove(&mut self, kind: Kind, name: &str) {
        let key = kind.key(name);
        self.custom.retain(|c| c.kind != kind || c.title != name);
        self.assigned.remove(&key);
        self.hidden.remove(&key);
    }
    pub fn save(
        &mut self,
        kind: Kind,
        old: Option<&str>,
        title: &str,
        content: &str,
        alias: &str,
    ) -> Result<(), String> {
        let name = title.trim();
        if name.is_empty() || name.chars().count() > 32 {
            return Err("请填写 1 至 32 个字符的命令名称".into());
        }
        let rows = self.entries(kind);
        if old != Some(name) && rows.iter().any(|c| c.name == name) {
            return Err("命令名称已存在".into());
        }
        let previous = rows.iter().find(|c| Some(c.name.as_str()) == old);
        if content.trim().is_empty()
            && !previous.is_some_and(|c| c.kind == Ai && c.index == Some(0))
        {
            return Err("请填写命令内容".into());
        }
        self.check_alias(kind, old.unwrap_or_default(), alias)?;
        let key = kind.key(name);
        if let Some(cmd) = previous.filter(|c| c.index.is_some()) {
            if kind != Ai || old != Some(name) {
                return Err("内置名称不能修改".into());
            }
            if content == AI[cmd.index.unwrap()].3 || content.trim().is_empty() {
                self.prompts.remove(name);
            } else {
                self.prompts.insert(name.to_string(), content.to_string());
            }
        } else {
            let new = Custom {
                kind,
                title: name.to_owned(),
                content: content.to_owned(),
            };
            if let Some(original) = self
                .custom
                .iter_mut()
                .find(|c| c.kind == kind && Some(c.title.as_str()) == old)
            {
                let old_key = kind.key(&original.title);
                *original = new;
                self.assigned.remove(&old_key);
                if self.hidden.remove(&old_key) {
                    self.hidden.insert(key.clone());
                }
            } else {
                self.custom.push(new)
            }
        }
        self.assign(kind, name, alias);
        Ok(())
    }
    pub fn assign(&mut self, kind: Kind, title: &str, alias: &str) {
        let key = kind.key(title);
        self.assigned.remove(&key);
        let default = self
            .entries(kind)
            .into_iter()
            .find(|c| c.name == title)
            .map(|c| c.alias)
            .unwrap_or_default();
        if alias != default {
            self.assigned.insert(key, alias.into());
        }
    }
    pub fn candidates(
        &self,
        kind: Kind,
        query: &str,
        pinyin: bool,
        markdown: bool,
    ) -> Vec<Command> {
        let term = normalize(query);
        let mut entries = self.entries(kind);
        entries.retain(|c| {
            c.enabled
                && match kind {
                    Markdown => markdown,
                    Ai => {
                        if markdown {
                            !c.source_only()
                        } else {
                            c.index == Some(0) || c.source_only() || c.index.is_none()
                        }
                    }
                }
                && (c.matches(&term, pinyin)
                    || (kind == Markdown && matches!(term.as_str(), "md" | "markdown")))
        });
        if !term.is_empty() {
            entries.sort_by_key(|c| c.alias != term)
        }
        entries
    }
    pub fn immediate(&self, kind: Kind, query: &str, entries: &[Command]) -> bool {
        let q = normalize(query);
        self.instant[kind.index()]
            && !q.is_empty()
            && entries.first().is_some_and(|c| c.alias == q)
            && !entries.iter().skip(1).any(|c| c.alias.starts_with(&q))
    }
}

impl Preferences {
    pub fn migrate(&mut self) {
        if self
            .commands
            .triggers
            .iter()
            .any(|k| symbol(k).as_ref() != Some(k))
            || self.commands.triggers[0] == self.commands.triggers[1]
        {
            self.commands.triggers = Config::default().triggers;
        }
        // The first native prototype stored a freeform list per Markdown
        // command and four prompt overrides. Keep the first usable alias.
        for (key, value) in std::mem::take(&mut self.shortcuts) {
            if let Some(name) = key.strip_prefix("5/") {
                let alias = normalize(value.split_whitespace().next().unwrap_or_default());
                if self.commands.check_alias(Markdown, name, &alias).is_ok() {
                    self.commands.assign(Markdown, name, &alias)
                }
            } else if let Some(name) = key.strip_prefix("6/")
                && !value.trim().is_empty()
            {
                self.commands.prompts.insert(name.into(), value);
            }
        }
    }
}

impl Ui {
    pub fn commands(self, kind: Kind, query: &str) -> Vec<Command> {
        self.data.with(|m| {
            m.prefs.commands.candidates(
                kind,
                query,
                m.prefs.aliases,
                crate::model::markdown(m.path()),
            )
        })
    }
    pub fn trigger(self, kind: Kind) -> String {
        self.prefs_version.get();
        self.data
            .with(|m| m.prefs.commands.trigger(kind).to_string())
    }
    pub fn edit_shortcuts(self, update: impl FnOnce(&mut Config)) {
        self.data.with(|m| update(&mut m.prefs.commands));
        self.prefs_version.update(|n| *n += 1);
        self.persist();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn controls_and_matching() {
        let mut c = Config::default();
        assert_eq!(c.entries(Markdown).len(), 23);
        assert_eq!(c.entries(Ai).len(), 6);
        assert!(c.set_trigger(Markdown, "＠"));
        assert_eq!(c.triggers, ["@", "/"]);
        assert!(!c.set_trigger(Ai, "标题"));
        assert_eq!(
            c.candidates(Markdown, "bt2", true, true)[0].name,
            "二级标题"
        );
        assert_eq!(c.candidates(Markdown, "bt", true, true).len(), 6);
        assert_eq!(c.candidates(Markdown, "biaoge", true, true)[0].name, "表格");
        assert_eq!(
            c.candidates(Markdown, "erjibt", true, true)[0].name,
            "二级标题"
        );
        assert_eq!(c.candidates(Markdown, "dj", false, true).len(), 0);
        assert!(c.candidates(Markdown, "bg", false, true).is_empty());
        assert_eq!(c.candidates(Markdown, "table", false, true)[0].name, "表格");
        assert!(c.check_alias(Markdown, "表格", "2").is_err());
        assert!(c.check_alias(Ai, "翻译", "rs").is_err());
        c.assign(Markdown, "表格", "2a");
        c.instant[0] = true;
        let rows = c.candidates(Markdown, "2", true, true);
        assert!(!c.immediate(Markdown, "2", &rows));
        assert!(c.immediate(Markdown, "2a", &c.candidates(Markdown, "2a", false, true)));
        c.hidden.insert(Markdown.key("表格"));
        assert!(c.candidates(Markdown, "2a", true, true).is_empty());
        assert!(c.candidates(Ai, "js", true, true).is_empty());
        assert_eq!(c.candidates(Ai, "js", true, false)[0].name, "解释文件结构");
    }
    #[test]
    fn migrate_legacy_aliases_and_prompts() {
        let mut prefs: Preferences = serde_json::from_str(
            r#"{"shortcuts":{"5/表格":"ＧＲＩＤ bg","6/总结笔记":"压缩为一句话"}}"#,
        )
        .unwrap();
        prefs.migrate();
        assert_eq!(
            prefs.commands.candidates(Markdown, "grid", false, true)[0].name,
            "表格"
        );
        assert_eq!(prefs.commands.prompt("总结笔记", false), "压缩为一句话");
        assert!(
            serde_json::to_value(&prefs)
                .unwrap()
                .get("shortcuts")
                .is_none()
        );
    }
    #[test]
    fn edits_and_custom_entries_survive_reload() {
        let mut c = Config::default();
        c.save(Ai, Some("总结笔记"), "总结笔记", "只总结原文", "abc")
            .unwrap();
        c.save(Markdown, None, "会议记录", "### {{选区}}", "meeting")
            .unwrap();
        c.hidden.insert(Markdown.key("会议记录"));
        c.save(
            Markdown,
            Some("会议记录"),
            "会议模板",
            "### {{选区}}",
            "meeting",
        )
        .unwrap();
        assert!(c.hidden.contains("markdown/会议模板"));
        let mut c: Config = serde_json::from_slice(&serde_json::to_vec(&c).unwrap()).unwrap();
        assert_eq!(c.prompt("总结笔记", true), "只总结原文");
        c.reset();
        assert_eq!(
            c.candidates(Markdown, "hymb", true, true)[0].name,
            "会议模板"
        );
        c.remove(Markdown, "会议模板");
        assert!(c.custom.is_empty());
    }
}
