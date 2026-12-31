// A profile is pinned to a canonical project path. Credentials stay in the keychain.
use crate::files::{Result, component};
use reqwest::{Client, Method, Request, Response, Url, multipart};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Clone, Deserialize, Serialize)]
pub struct Settings {
    pub mode: String,
    #[serde(default)]
    pub folder: String,
    pub provider: String,
    pub bucket: String,
    pub region: String,
    pub endpoint: String,
    #[serde(default)]
    pub prefix: String,
    #[serde(default)]
    pub base: String,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Keys {
    pub access: String,
    pub secret: String,
}

#[derive(Default, Clone, Deserialize, Serialize)]
pub struct Profile {
    pub settings: Option<Settings>,
    keys: Option<Keys>,
}

pub(crate) fn https(value: &str) -> bool {
    Url::parse(value).is_ok_and(|u| {
        u.scheme() == "https"
            && u.host_str().is_some()
            && u.username().is_empty()
            && u.password().is_none()
            && u.query().is_none()
            && u.fragment().is_none()
    }) && !value.contains(['(', ')', '<', '>', ' ', '\\'])
}

impl Settings {
    fn validate(&self, probe: bool) -> Result<()> {
        if !probe && !self.folder.split('/').all(component) {
            return Err("无效的图片目录".into());
        }
        if self.mode == "local" && !probe {
            return Ok(());
        }
        let endpoint = matches!(self.provider.as_str(), "s3" | "minio" | "r2");
        if self.mode != "cloud"
            || (!endpoint && !matches!(self.provider.as_str(), "oss" | "cos" | "kodo"))
            || (endpoint && !https(&self.endpoint))
            || !self.bucket.starts_with(|s: char| s.is_ascii_alphanumeric())
            || self.bucket.contains("..")
            || !self
                .bucket
                .chars()
                .all(|s| s.is_ascii_alphanumeric() || "-._".contains(s))
            || (!matches!(self.provider.as_str(), "r2" | "kodo") && self.region.is_empty())
            || !self
                .region
                .chars()
                .all(|s| s.is_ascii_alphanumeric() || s == '-')
            || (!probe
                && (!https(&self.base)
                    || (!self.prefix.is_empty() && !self.prefix.split('/').all(component))))
        {
            return Err("无效的对象存储配置".into());
        }
        Ok(())
    }
}

// Isolated smoke runs must never read or write the user's keychain.
#[cfg(feature = "smoke")]
static TEST_PROFILES: std::sync::LazyLock<
    std::sync::Mutex<std::collections::HashMap<String, Profile>>,
> = std::sync::LazyLock::new(Default::default);
#[cfg(all(target_os = "macos", not(feature = "smoke")))]
const SERVICE: &str = "PaperIsle.ImageStorage";
impl Profile {
    #[cfg(feature = "smoke")]
    pub fn load(id: &str) -> Result<Self> {
        Ok(TEST_PROFILES
            .lock()
            .map_err(|_| "测试存储不可用")?
            .get(id)
            .cloned()
            .unwrap_or_default())
    }
    #[cfg(all(target_os = "macos", not(feature = "smoke")))]
    pub fn load(id: &str) -> Result<Self> {
        match security_framework::passwords::get_generic_password(SERVICE, id) {
            Ok(bytes) => {
                let profile: Profile =
                    serde_json::from_slice(&bytes).map_err(|_| "图片配置读取失败")?;
                if let Some(settings) = &profile.settings {
                    settings.validate(false)?;
                }
                Ok(profile)
            }
            Err(e) if e.code() == -25300 => Ok(Self::default()), // errSecItemNotFound
            Err(_) => Err("无法访问系统钥匙串，请检查访问权限".into()),
        }
    }

    #[cfg(all(not(target_os = "macos"), not(feature = "smoke")))]
    pub fn load(_: &str) -> Result<Self> {
        Ok(Self::default())
    }

    pub fn save(&self, id: &str) -> Result<()> {
        #[cfg(feature = "smoke")]
        {
            TEST_PROFILES
                .lock()
                .map_err(|_| "测试存储不可用")?
                .insert(id.to_owned(), self.clone());
            Ok(())
        }
        #[cfg(all(target_os = "macos", not(feature = "smoke")))]
        {
            let data = serde_json::to_vec(self).map_err(|_| "图片配置保存失败")?;
            security_framework::passwords::set_generic_password(SERVICE, id, &data)
                .map_err(|_| "无法写入系统钥匙串".into())
        }
        #[cfg(all(not(target_os = "macos"), not(feature = "smoke")))]
        Err("暂不支持此系统的钥匙串".into())
    }

    pub fn configure(&self, config: Settings, keys: Option<Keys>, probe: bool) -> Result<Self> {
        config.validate(probe)?;
        let keys = if config.mode == "cloud" {
            let reuse = self.settings.as_ref().is_some_and(|s| {
                s.mode == "cloud" && s.provider == config.provider && s.endpoint == config.endpoint
            });
            let keys = keys
                .or_else(|| if reuse { self.keys.clone() } else { None })
                .ok_or("credentials")?;
            if keys.access.trim().is_empty() || keys.secret.trim().is_empty() {
                return Err("credentials".into());
            }
            Some(Keys {
                access: keys.access.trim().into(),
                secret: keys.secret.trim().into(),
            })
        } else {
            None
        };
        Ok(Self {
            settings: Some(config),
            keys,
        })
    }

    pub fn folder(&self) -> &str {
        self.settings
            .as_ref()
            .map_or("images", |c| c.folder.as_str())
    }

    pub async fn probe(&self) -> Value {
        match self.request(None).await {
            Ok(()) => json!({"ok":true}),
            Err(code) => json!({"ok":false, "code":code}),
        }
    }

    pub async fn upload(&self, name: &str, mime: &str, data: Vec<u8>) -> Value {
        let Some(c) = &self.settings else {
            return json!({});
        };
        if c.mode != "cloud" {
            return json!({});
        }
        let key = if c.prefix.is_empty() {
            name.into()
        } else {
            format!("{}/{name}", c.prefix)
        };
        match self.request(Some((&key, mime, data))).await {
            Ok(()) => json!({"url":format!("{}/{}", c.base, encode_key(&key))}),
            Err(_) => json!({"uploadFailed":true}),
        }
    }

    // The probe and upload share credentials, but never the HTTP operation or body.
    async fn request(&self, upload: Option<(&str, &str, Vec<u8>)>) -> Result<()> {
        let c = self.settings.as_ref().ok_or("credentials")?;
        let keys = self.keys.as_ref().ok_or("credentials")?;
        let client = Client::builder()
            .https_only(true)
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(if upload.is_some() { 30 } else { 10 }))
            .build()
            .map_err(network)?;
        let req = if c.provider == "kodo" {
            kodo_request(&client, c, keys, upload).await?
        } else {
            signed_request(&client, c, keys, upload)?
        };
        checked(client.execute(req).await.map_err(network)?)?;
        Ok(())
    }
}

fn encode_key(key: &str) -> String {
    use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
    const ESCAPING: percent_encoding::AsciiSet = NON_ALPHANUMERIC
        .remove(b'-')
        .remove(b'_')
        .remove(b'.')
        .remove(b'~')
        .remove(b'/');
    utf8_percent_encode(key, &ESCAPING).to_string()
}

fn network(e: reqwest::Error) -> String {
    if e.is_timeout() {
        "timeout"
    } else {
        "unreachable"
    }
    .into()
}
fn checked(response: Response) -> Result<Response> {
    Err(match response.status().as_u16() {
        200..=299 => return Ok(response),
        401 | 403 => "denied",
        404 | 631 => "missing",
        301 | 307 | 400 => "endpoint",
        408 | 504 => "timeout",
        _ => "unreachable",
    }
    .into())
}

fn signed_request(
    client: &Client,
    c: &Settings,
    keys: &Keys,
    upload: Option<(&str, &str, Vec<u8>)>,
) -> Result<Request> {
    let bucket = &c.bucket;
    let region = &c.region;
    let base = match c.provider.as_str() {
        "oss" => format!("https://{bucket}.{region}.aliyuncs.com"),
        "cos" => format!("https://{bucket}.cos.{region}.myqcloud.com"),
        _ => format!("{}/{bucket}", c.endpoint),
    };
    let mut req = if let Some((key, mime, bytes)) = upload {
        let put = client
            .put(format!("{base}/{}", encode_key(key)))
            .body(bytes)
            .header("Content-Type", mime);
        match c.provider.as_str() {
            "oss" => put.header("x-oss-forbid-overwrite", "true"),
            "cos" => put.header("x-cos-forbid-overwrite", "true"),
            _ => put.header("If-None-Match", "*"),
        }
    } else if c.provider == "oss" {
        client.get(format!("{base}/?bucketInfo"))
    } else {
        client.request(Method::HEAD, base)
    }
    .build()
    .map_err(network)?;
    match c.provider.as_str() {
        "oss" => reqsign::AliyunOssSigner::new(bucket).sign(
            &mut req,
            &reqsign::AliyunCredential {
                access_key_id: keys.access.clone(),
                access_key_secret: keys.secret.clone(),
                security_token: None,
                expires_in: None,
            },
        ),
        "cos" => reqsign::TencentCosSigner::new().sign(
            &mut req,
            &reqsign::TencentCosCredential {
                secret_id: keys.access.clone(),
                secret_key: keys.secret.clone(),
                security_token: None,
                expires_in: None,
            },
        ),
        _ => reqsign::AwsV4Signer::new("s3", if region.is_empty() { "auto" } else { region }).sign(
            &mut req,
            &reqsign::AwsCredential {
                access_key_id: keys.access.clone(),
                secret_access_key: keys.secret.clone(),
                session_token: None,
                expires_in: None,
            },
        ),
    }
    .map_err(|_| "endpoint")?;
    Ok(req)
}

async fn kodo_request(
    client: &Client,
    c: &Settings,
    keys: &Keys,
    upload: Option<(&str, &str, Vec<u8>)>,
) -> Result<Request> {
    let credential = qiniu_credential::Credential::new(keys.access.clone(), keys.secret.clone());
    let Some((key, mime, data)) = upload else {
        let url = format!("https://uc.qiniuapi.com/v2/bucketInfo?bucket={}", c.bucket);
        let auth = credential.authorization_v1_for_request(
            &url.parse().map_err(|_| "endpoint")?,
            None,
            &[],
        );
        return client
            .post(url)
            .header("Authorization", auth)
            .build()
            .map_err(network);
    };
    let region = client
        .get("https://uc.qiniuapi.com/v4/query")
        .query(&[("ak", &keys.access), ("bucket", &c.bucket)])
        .send()
        .await
        .map_err(network)?;
    let info: Value = checked(region)?.json().await.map_err(network)?;
    let host = info["hosts"][0]["up"]["domains"][0]
        .as_str()
        .ok_or("endpoint")?;
    if !host
        .chars()
        .all(|s| s.is_ascii_alphanumeric() || ".-".contains(s))
        || ![".qiniup.com", ".qbox.me", ".qiniuapi.com", ".qiniu.com"]
            .iter()
            .any(|suffix| host.ends_with(suffix))
    {
        return Err("endpoint".into());
    }
    let deadline = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| "timeout")?
        .as_secs()
        + 300;
    let policy =
        json!({"scope":format!("{}:{key}", c.bucket), "insertOnly":1, "deadline":deadline});
    let token = credential.sign_with_data(policy.to_string().as_bytes());
    let file = multipart::Part::bytes(data)
        .file_name("image")
        .mime_str(mime)
        .map_err(network)?;
    let form = multipart::Form::new()
        .text("token", token)
        .text("key", key.to_owned())
        .part("file", file);
    client
        .post(format!("https://{host}/"))
        .multipart(form)
        .build()
        .map_err(network)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn settings(provider: &str) -> Settings {
        Settings {
            mode: "cloud".into(),
            folder: "images".into(),
            provider: provider.into(),
            bucket: "notes-123".into(),
            region: match provider {
                "oss" => "oss-cn-hangzhou",
                "cos" => "ap-guangzhou",
                "r2" | "kodo" => "",
                _ => "us-east-1",
            }
            .into(),
            endpoint: "https://example.invalid".into(),
            prefix: "图片".into(),
            base: "https://cdn.example.invalid".into(),
        }
    }
    fn keys() -> Keys {
        Keys {
            access: "demo".into(),
            secret: "fake-secret".into(),
        }
    }

    #[test]
    fn secrets_are_pinned_to_service_and_never_in_public_settings() {
        let original = Profile::default()
            .configure(settings("s3"), Some(keys()), false)
            .unwrap();
        assert!(original.configure(settings("s3"), None, true).is_ok());
        assert!(original.configure(settings("minio"), None, true).is_err());
        let mut other = settings("s3");
        other.endpoint = "https://other.invalid".into();
        assert!(original.configure(other, None, true).is_err());
        assert!(
            !serde_json::to_string(&original.settings)
                .unwrap()
                .contains("fake-secret")
        );
        let mut bad = settings("s3");
        bad.folder = "../escape".into();
        assert!(original.configure(bad, None, false).is_err());
    }

    #[test]
    fn bucket_probes_have_no_upload_body_and_object_keys_are_encoded() {
        let client = Client::new();
        for provider in ["s3", "r2", "minio", "oss", "cos"] {
            let c = settings(provider);
            let probe = signed_request(&client, &c, &keys(), None).unwrap();
            assert!(probe.body().is_none());
            assert_eq!(
                probe.method(),
                if provider == "oss" {
                    Method::GET
                } else {
                    Method::HEAD
                }
            );
            assert!(probe.headers().contains_key("authorization"));
            let put = signed_request(
                &client,
                &c,
                &keys(),
                Some(("图片/a b.png", "image/png", vec![1])),
            )
            .unwrap();
            assert_eq!(put.method(), Method::PUT);
            assert!(
                put.url().path().ends_with("/%E5%9B%BE%E7%89%87/a%20b.png"),
                "{provider} {}",
                put.url().path()
            );
            assert!(put.headers().contains_key("authorization"));
        }
    }

    #[tokio::test]
    async fn kodo_probe_uses_only_metadata_api() {
        let req = kodo_request(&Client::new(), &settings("kodo"), &keys(), None)
            .await
            .unwrap();
        assert_eq!(req.url().path(), "/v2/bucketInfo");
        assert!(req.headers().contains_key("authorization"));
        assert!(req.body().is_none());
    }
}
