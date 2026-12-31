// Only public configuration enters the form. Credential fields are transient,
// cleared on provider changes and after saving; saved keys stay in Profile.
use crate::{
    files::{self, Result},
    model,
    preferences::{hint, section_title, segment, segments},
    runtime,
    storage::{Keys, Settings},
    ui::*,
    workspace::Ui,
};
use nsh_core::{
    element::desktop::{MenuItem, popup_menu},
    prelude::*,
};
use percent_encoding::{CONTROLS, utf8_percent_encode};
use regex::Regex;
use std::sync::LazyLock;

struct Service {
    id: &'static str,
    name: &'static str,
    endpoint: &'static str,
    region: &'static str,
}
const SERVICES: [Service; 6] = [
    Service {
        id: "s3",
        name: "S3 兼容",
        endpoint: "https://s3.us-east-1.amazonaws.com",
        region: "us-east-1",
    },
    Service {
        id: "minio",
        name: "MinIO",
        endpoint: "https://minio.example.com",
        region: "us-east-1",
    },
    Service {
        id: "r2",
        name: "Cloudflare R2",
        endpoint: "https://<账户 ID>.r2.cloudflarestorage.com",
        region: "",
    },
    Service {
        id: "oss",
        name: "阿里云 OSS",
        endpoint: "",
        region: "oss-cn-hangzhou",
    },
    Service {
        id: "cos",
        name: "腾讯云 COS",
        endpoint: "",
        region: "ap-guangzhou",
    },
    Service {
        id: "kodo",
        name: "七牛云 Kodo",
        endpoint: "",
        region: "",
    },
];
fn service(id: &str) -> &'static Service {
    SERVICES.iter().find(|s| s.id == id).unwrap_or(&SERVICES[0])
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            mode: "local".into(),
            provider: "s3".into(),
            folder: "images".into(),
            prefix: "images".into(),
            base: String::new(),
            bucket: String::new(),
            endpoint: String::new(),
            region: String::new(),
        }
    }
}
fn folder_path(raw: &str) -> Result<String> {
    static VALID: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^[\p{L}\p{M}0-9_][\p{L}\p{M}0-9_ .-]*$").unwrap());
    let path = raw.trim().trim_end_matches('/');
    if !path
        .split('/')
        .all(|s| files::component(s) && VALID.is_match(s) && !s.ends_with(['.', ' ']))
    {
        return Err("请填写项目内的相对目录，例如 assets/images。".into());
    }
    Ok(path.into())
}
fn url(raw: &str, label: &str) -> Result<String> {
    let value = raw.trim().trim_end_matches('/');
    if !crate::storage::https(value) || value.chars().any(char::is_whitespace) {
        return Err(format!("请填写有效的{label}，以 https:// 开头。"));
    }
    Ok(value.to_string())
}
fn validated(mut cfg: Settings, probe: bool) -> Result<Settings> {
    if !probe {
        cfg.folder = folder_path(&cfg.folder)?
    }
    if cfg.mode == "local" && !probe {
        return Ok(Settings {
            folder: cfg.folder,
            ..Default::default()
        });
    }
    if cfg.mode != "cloud" || service(&cfg.provider).id != cfg.provider {
        return Err("请选择存储方式。".into());
    }
    let s = service(&cfg.provider);
    cfg.bucket = cfg.bucket.trim().into();
    if !cfg.bucket.starts_with(|c: char| c.is_ascii_alphanumeric())
        || cfg.bucket.contains("..")
        || !cfg
            .bucket
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c))
    {
        return Err("请填写有效的存储桶名称。".into());
    }
    if s.id == "cos"
        && !cfg
            .bucket
            .rsplit_once('-')
            .is_some_and(|(_, n)| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()))
    {
        return Err("腾讯云存储桶名称须包含 APPID。".into());
    }
    cfg.region = cfg.region.trim().into();
    if s.region.is_empty() {
        cfg.region.clear()
    } else if cfg.region.is_empty()
        || !cfg
            .region
            .chars()
            .all(|c| c == '-' || c.is_ascii_alphanumeric())
    {
        return Err("请填写存储桶所在的地域。".into());
    }
    cfg.endpoint = if s.endpoint.is_empty() {
        String::new()
    } else {
        url(&cfg.endpoint, "服务端点")?
    };
    if !probe {
        cfg.base = url(&cfg.base, "访问域名")?;
        cfg.prefix = if cfg.prefix.trim().is_empty() {
            String::new()
        } else {
            folder_path(&cfg.prefix)?
        };
    }
    Ok(cfg)
}
pub fn image_link(path: &str, folder: &str, name: &str) -> String {
    let from = model::parent(path)
        .split('/')
        .filter(|v| !v.is_empty())
        .collect::<Vec<_>>();
    let to = folder.split('/').collect::<Vec<_>>();
    let common = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
    let target = to[common..]
        .iter()
        .copied()
        .chain([name])
        .collect::<Vec<_>>()
        .join("/");
    const ESCAPE: &percent_encoding::AsciiSet = &CONTROLS
        .add(b' ')
        .add(b'%')
        .add(b'#')
        .add(b'?')
        .add(b'(')
        .add(b')');
    format!(
        "{}{}",
        "../".repeat(from.len() - common),
        utf8_percent_encode(&target, ESCAPE)
    )
}
fn error_message(code: &str) -> String {
    match code {
        "credentials" => "请填写完整的访问密钥。",
        "denied" => "存储桶拒绝访问，请检查密钥和读取权限。",
        "missing" => "未找到存储桶，请确认名称和地域。",
        "endpoint" => "请确认服务端点和存储桶所在的地域。",
        "timeout" => "连接超时，请检查网络后重试。",
        "unreachable" => "无法连接，请检查网络和服务端点。",
        _ => code,
    }
    .into()
}

#[derive(Clone, Copy)]
struct Form {
    ui: Ui,
    id: Stored<String>,
    owner: Owner,
    cloud: Signal<bool>,
    provider: Signal<String>,
    folder: Signal<String>,
    endpoint: Signal<String>,
    bucket: Signal<String>,
    region: Signal<String>,
    base: Signal<String>,
    prefix: Signal<String>,
    access: Signal<String>,
    secret: Signal<String>,
    saved: Signal<Option<(String, String)>>,
    status: Signal<(String, bool)>,
    testing: Signal<bool>,
    generation: Stored<u64>,
}
impl Form {
    fn new(ui: Ui, id: String, config: Settings) -> Self {
        let cloud = config.mode == "cloud";
        Self {
            ui,
            id: stored(id),
            owner: Owner::current(),
            cloud: signal(cloud),
            saved: signal(cloud.then(|| (config.provider.clone(), config.endpoint.clone()))),
            provider: signal(config.provider),
            folder: signal(config.folder),
            endpoint: signal(config.endpoint),
            bucket: signal(config.bucket),
            region: signal(config.region),
            base: signal(config.base),
            prefix: signal(config.prefix),
            access: signal(String::new()),
            secret: signal(String::new()),
            testing: signal(false),
            generation: stored(0),
            status: signal((String::new(), false)),
        }
    }
    fn config(self) -> Settings {
        Settings {
            mode: if self.cloud.get_untracked() {
                "cloud"
            } else {
                "local"
            }
            .into(),
            folder: self.folder.get_untracked(),
            provider: self.provider.get_untracked(),
            endpoint: self.endpoint.get_untracked(),
            bucket: self.bucket.get_untracked(),
            region: self.region.get_untracked(),
            base: self.base.get_untracked(),
            prefix: self.prefix.get_untracked(),
        }
    }
    fn clear(self) {
        self.status.set((String::new(), false));
        self.testing.set(false);
        self.generation.with(|n| *n += 1);
    }
    fn choose(self, id: &str) {
        if self.provider.get_untracked() == id {
            return;
        }
        self.clear();
        for field in [
            self.access,
            self.secret,
            self.bucket,
            self.region,
            self.endpoint,
            self.base,
        ] {
            field.set(String::new())
        }
        self.prefix.set("images".into());
        self.provider.set(id.into());
    }
    fn save(self, probe: bool) -> Result<()> {
        self.clear();
        let cfg = validated(self.config(), probe)?;
        let access = self.access.get_untracked();
        let secret = self.secret.get_untracked();
        let keys = (cfg.mode == "cloud" && (!access.is_empty() || !secret.is_empty()))
            .then_some(Keys { access, secret });
        let services = self.ui.services();
        let profile = {
            let mut projects = services.projects.lock()?;
            let p = projects.get_mut(&self.id.get()).ok_or("请先打开项目")?;
            let profile = p
                .profile
                .configure(cfg.clone(), keys, probe)
                .map_err(|e| error_message(&e))?;
            if !probe {
                profile.save(&files::digest(p.root.as_os_str().as_encoded_bytes()))?;
                p.profile = profile.clone()
            }
            profile
        };
        if probe {
            self.testing.set(true);
            let ticket = self.generation.get();
            self.owner.run(move || {
                spawn(async move {
                    let response = runtime()
                        .spawn(async move { profile.probe().await })
                        .await
                        .unwrap_or_default();
                    if ticket != self.generation.get() {
                        return;
                    }
                    self.testing.set(false);
                    self.status.set(if response["ok"] == true {
                        ("连接成功，未检查上传权限。".into(), false)
                    } else {
                        (
                            error_message(response["code"].as_str().unwrap_or("unreachable")),
                            true,
                        )
                    });
                });
            });
        } else {
            self.access.set(String::new());
            self.secret.set(String::new());
            self.saved
                .set((cfg.mode == "cloud").then(|| (cfg.provider.clone(), cfg.endpoint.clone())));
            self.folder.set(cfg.folder);
            self.base.set(cfg.base);
            self.prefix.set(cfg.prefix);
            self.provider.set(cfg.provider);
            self.endpoint.set(cfg.endpoint);
            self.bucket.set(cfg.bucket);
            self.region.set(cfg.region);
            self.status.set(("已应用到当前项目".into(), false));
        }
        Ok(())
    }
    fn apply(self, probe: bool) {
        if self.testing.get_untracked() || self.id.get().is_empty() {
            return;
        }
        if let Err(e) = self.save(probe) {
            self.status.set((e, true))
        }
    }
    fn field(
        self,
        key: &str,
        value: Signal<String>,
        caption: &str,
        placeholder: &'static str,
    ) -> View {
        let credential = matches!(key, "access" | "secret");
        let focus = signal(false);
        view()
            .gap(px(6.))
            .flex_1()
            .min_w(px(0.))
            .child(label(caption, 13., TEXT).line_height(px(19.5)))
            .child(
                nsh_base::input()
                    .label(caption.to_owned())
                    .test_id(&format!("storage-{key}"))
                    .value(value)
                    .masked(key == "secret")
                    .placeholder_color(|| color(DIM))
                    .placeholder(move || {
                        let reuse = credential
                            && self.saved.get().is_some_and(|(p, e)| {
                                p == self.provider.get() && e == self.endpoint.get()
                            });
                        if reuse {
                            "已保存在系统钥匙串".to_string()
                        } else {
                            placeholder.to_string()
                        }
                    })
                    .h(px(37.))
                    .w_full()
                    .border_1()
                    .border_color(RULE)
                    .rounded(px(7.))
                    .bg(PAPER)
                    .px(px(11.))
                    .text_size(px(14.))
                    .text_color(INK)
                    .on_change(move |s: &str| {
                        self.clear();
                        value.set(s.into())
                    })
                    .on_focus(move || focus.set(true))
                    .on_blur(move || focus.set(false))
                    .style_when(focus, |s| s.border_color(ACCENT)),
            )
    }
    fn fields(self) -> View {
        let cloud = self.cloud.get();
        let s = service(&self.provider.get());
        let mut rows = view()
            .py(px(10.))
            .pt(px(18.))
            .border_t_1()
            .border_color(EDGE)
            .gap(px(15.));
        if cloud {
            if !s.endpoint.is_empty() {
                rows = rows.child(row().child(self.field(
                    "endpoint",
                    self.endpoint,
                    "服务端点",
                    s.endpoint,
                )))
            }
            rows = rows
                .child(
                    row()
                        .gap(px(15.))
                        .child(self.field(
                            "bucket",
                            self.bucket,
                            if s.id == "kodo" {
                                "空间名称"
                            } else {
                                "存储桶"
                            },
                            if s.id == "cos" {
                                "notes-1250000000"
                            } else {
                                "my-notes"
                            },
                        ))
                        .when(!s.region.is_empty(), |v| {
                            v.child(self.field("region", self.region, "地域", s.region))
                        }),
                )
                .child(
                    row()
                        .gap(px(15.))
                        .child(self.field("base", self.base, "访问域名", "https://cdn.example.com"))
                        .child(self.field("prefix", self.prefix, "上传目录", "留空则上传到根目录")),
                )
                .child(
                    row()
                        .gap(px(15.))
                        .child(self.field(
                            "access",
                            self.access,
                            match s.id {
                                "cos" => "SecretId",
                                "kodo" => "AccessKey",
                                _ => "Access Key ID",
                            },
                            "填写访问密钥",
                        ))
                        .child(self.field(
                            "secret",
                            self.secret,
                            match s.id {
                                "cos" | "kodo" => "SecretKey",
                                "oss" => "AccessKey Secret",
                                _ => "Secret Access Key",
                            },
                            "填写密钥密码",
                        )),
                );
        }
        rows.child(row().child(self.field(
            "folder",
            self.folder,
            if cloud {
                "本地副本目录"
            } else {
                "图片目录"
            },
            "images",
        )))
    }
    fn preview(self) -> String {
        if self.cloud.get() {
            let base = self.base.get();
            let base = base.trim().trim_end_matches('/');
            let prefix = self.prefix.get();
            let dir = prefix.trim().trim_end_matches('/');
            [
                if base.is_empty() {
                    "https://cdn.example.com"
                } else {
                    base
                },
                dir,
                "photo.png",
            ]
            .into_iter()
            .filter(|v| !v.is_empty())
            .collect::<Vec<_>>()
            .join("/")
        } else {
            let folder = self.folder.get();
            let dir = folder.trim().trim_end_matches('/');
            self.ui.data.with(|m| {
                image_link(
                    m.path(),
                    if dir.is_empty() { "images" } else { dir },
                    "photo.png",
                )
            })
        }
    }
}
pub fn section(ui: Ui) -> View {
    let (id, name) = ui.data.with(|m| {
        m.library()
            .map(|l| (l.id.clone(), l.name.clone()))
            .unwrap_or_else(|| (String::new(), "未打开项目".into()))
    });
    let config = ui
        .services()
        .projects
        .lock()
        .ok()
        .and_then(|m| m.get(&id)?.profile.settings.clone())
        .unwrap_or_default();
    let disabled = id.is_empty();
    let form = Form::new(ui, id, config);
    view()
        .child(
            row()
                .h(px(29.4))
                .mb(px(7.))
                .child(section_title("图片存储").flex_1())
                .child(label(name, 13., MUTED).truncate()),
        )
        .child(
            row()
                .h(px(59.))
                .child(label("保存位置", 15., BODY).flex_1())
                .child(dynamic(move || {
                    segments()
                        .child(
                            segment(
                                "项目目录",
                                Some("Folder"),
                                !form.cloud.get(),
                                move || {
                                    form.clear();
                                    form.cloud.set(false)
                                },
                            )
                            .test_id("storage-local"),
                        )
                        .child(
                            segment("对象存储", Some("Cloud"), form.cloud.get(), move || {
                                form.clear();
                                form.cloud.set(true)
                            })
                            .test_id("storage-cloud"),
                        )
                })),
        )
        .child(dynamic(move || {
            form.cloud.get().then(|| {
                row()
                    .h(px(59.))
                    .border_t_1()
                    .border_color(EDGE)
                    .child(label("服务商", 15., BODY).flex_1())
                    .child(
                        btn(move || {
                            drop(popup_menu(
                                SERVICES
                                    .iter()
                                    .map(|s| {
                                        MenuItem::new(s.name)
                                            .checked(form.provider.get() == s.id)
                                            .on_select(move || form.choose(s.id))
                                    })
                                    .collect(),
                            ))
                        })
                        .test_id("storage-provider")
                        .w(px(200.))
                        .h(px(35.))
                        .px(px(13.))
                        .bg(SOFT)
                        .rounded(px(8.))
                        .child(
                            text(move || service(&form.provider.get()).name)
                                .text_size(px(14.))
                                .text_color(INK)
                                .flex_1(),
                        )
                        .child(icon("ChevronDown", 15., ICON)),
                    )
            })
        }))
        .child(dynamic(move || form.fields()))
        .child(
            row()
                .h(px(18.))
                .mt(px(2.))
                .gap(px(7.))
                .child(icon("ArrowRight", 14., PURPLE))
                .child(
                    text(move || form.preview())
                        .font_family("Menlo")
                        .text_size(px(12.))
                        .text_color(PURPLE)
                        .truncate()
                        .flex_1(),
                ),
        )
        .child(dynamic(move || {
            hint(if form.cloud.get() {
                "上传成功后写入图片直链，失败时保留本地引用。"
            } else {
                "粘贴、拖入或选择的图片将统一放在项目根目录下，自动生成相对路径。"
            })
            .mt(px(10.))
        }))
        .child(dynamic(move || {
            form.cloud.get().then(|| {
                row()
                    .mt(px(7.))
                    .gap(px(7.))
                    .h(px(19.))
                    .child(icon("KeyRound", 14., MUTED))
                    .child(label("密钥存入系统钥匙串，仅供当前项目使用。", 12., ICON))
            })
        }))
        .child(
            row()
                .gap(px(10.))
                .mt(px(15.))
                .border_t_1()
                .border_color(EDGE)
                .pt(px(14.))
                .min_h(px(51.))
                .child(dynamic(move || {
                    let (message, err) = form.status.get();
                    let pending = form.testing.get();
                    row()
                        .flex_1()
                        .gap(px(5.))
                        .when(!message.is_empty(), |s| {
                            s.child(icon(
                                if err { "CircleAlert" } else { "CircleCheck" },
                                15.,
                                if err { WARN } else { PURPLE },
                            ))
                        })
                        .child(
                            label(
                                if pending {
                                    "正在检查存储桶访问权限…".into()
                                } else if message.is_empty() {
                                    "仅影响新图片，已有图片不会重新上传".into()
                                } else {
                                    message
                                },
                                13.,
                                if err { WARN } else { MUTED },
                            )
                            .flex_1(),
                        )
                }))
                .child(dynamic(move || {
                    form.cloud.get().then(|| {
                        btn(move || form.apply(true))
                            .test_id("storage-test")
                            .border_1()
                            .border_color(RULE)
                            .gap(px(6.))
                            .h(px(36.))
                            .px(px(12.))
                            .style_when(move || disabled || form.testing.get(), |s| s.opacity(0.44))
                            .child(icon("PlugZap", 15., PURPLE))
                            .child(label("测试连接", 13., PURPLE))
                    })
                }))
                .child(
                    primary("保存设置", move || form.apply(false))
                        .test_id("storage-save")
                        .bg(PURPLE)
                        .w(px(82.))
                        .h(px(36.))
                        .style_when(move || disabled || form.testing.get(), |s| s.opacity(0.44)),
                ),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::Profile;

    fn cloud(id: &str) -> Settings {
        Settings {
            mode: "cloud".into(),
            provider: id.into(),
            endpoint: " https://storage.example.invalid/ ".into(),
            region: "us-east-1".into(),
            bucket: " notes-1250000000 ".into(),
            base: " https://cdn.example.invalid/ ".into(),
            prefix: "图 库/".into(),
            ..Default::default()
        }
    }

    #[test]
    fn provider_fields_and_read_only_checks() {
        for service in SERVICES {
            let cfg = validated(cloud(service.id), false).unwrap();
            assert_eq!(cfg.bucket, "notes-1250000000");
            assert_eq!(cfg.base, "https://cdn.example.invalid");
            assert_eq!(cfg.prefix, "图 库");
            assert_eq!(cfg.region.is_empty(), service.region.is_empty());
            assert_eq!(cfg.endpoint.is_empty(), service.endpoint.is_empty());
            let profile = Profile::default()
                .configure(
                    cfg.clone(),
                    Some(Keys {
                        access: "example".into(),
                        secret: "sample".into(),
                    }),
                    false,
                )
                .unwrap();
            let connection = Settings {
                folder: "../".into(),
                prefix: ".".into(),
                base: String::new(),
                ..cfg
            };
            assert!(validated(connection.clone(), false).is_err());
            let probe = validated(connection, true).unwrap();
            assert!(profile.configure(probe, None, true).is_ok());
            let local = validated(
                Settings {
                    mode: "local".into(),
                    ..cloud(service.id)
                },
                false,
            )
            .unwrap();
            assert!(local.bucket.is_empty() && local.endpoint.is_empty());
            let profile = profile.configure(local, None, false).unwrap();
            assert!(serde_json::to_value(profile).unwrap()["keys"].is_null());
        }
    }

    #[test]
    fn invalid_destinations_never_reach_a_storage_request() {
        for s in [
            "",
            "/root",
            "../outside",
            "assets//images",
            "node_modules",
            "a/.git",
            "a/..",
            "folder.",
            "my\\dir",
        ] {
            assert!(folder_path(s).is_err(), "{s}");
        }
        for s in [
            "http://example.invalid",
            "https://foo:bar@host.example",
            "https://foo.example/?x=1",
            "https://foo.example/#hash",
        ] {
            assert!(
                validated(
                    Settings {
                        endpoint: s.into(),
                        ..cloud("r2")
                    },
                    true
                )
                .is_err()
            );
        }
        assert!(
            validated(
                Settings {
                    bucket: "missing-appid".into(),
                    ..cloud("cos")
                },
                true
            )
            .is_err()
        );
        assert!(
            validated(
                Settings {
                    region: String::new(),
                    ..cloud("oss")
                },
                true
            )
            .is_err()
        );
        assert!(validated(cloud("unknown"), true).is_err());
    }

    #[test]
    fn relative_links_round_trip_inside_the_project() {
        for (from, folder, path) in [
            ("README.md", "images", "images/photo.png"),
            ("章节/文稿.md", "章节", "photo.png"),
            ("notes/part/a.md", "notes/assets", "../assets/photo.png"),
            ("b/a.md", "assets/img dir", "../assets/img%20dir/photo.png"),
        ] {
            assert_eq!(image_link(from, folder, "photo.png"), path);
            assert_eq!(
                model::relative_link(from, path),
                Some(format!("{folder}/photo.png"))
            );
        }
        let path = image_link("草稿/稿件.md", "图片", "一 (1)#%.png");
        assert_eq!(
            model::relative_link("草稿/稿件.md", &path).as_deref(),
            Some("图片/一 (1)#%.png")
        );
    }
}
