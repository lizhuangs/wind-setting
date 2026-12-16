//! 云听写凭据独立于设置清单，只在用户打开对话框时访问本机文件。
use crate::state::AppState;
use std::path::Path;
use wind_config::voice_cloud::{
    ALI_MODEL, ALI_URL, CloudVoice, Engine, FILE, VOLC_RESOURCE, VOLC_URL,
};
use windui::prelude::*;

#[derive(Clone, Copy)]
struct Form {
    endpoint: Signal<String>,
    model: Signal<String>,
    key: Signal<String>,
    app: Signal<String>,
}

impl Form {
    fn new() -> Self {
        Self {
            endpoint: signal(String::new()),
            model: signal(String::new()),
            key: signal(String::new()),
            app: signal(String::new()),
        }
    }

    fn reset(self, engine: Engine, saved: Option<&CloudVoice>) {
        let (url, model) = if engine == Engine::Volc {
            (VOLC_URL, VOLC_RESOURCE)
        } else {
            (ALI_URL, ALI_MODEL)
        };
        let saved = saved.filter(|s| s.engine == engine);
        self.endpoint
            .set(saved.map_or_else(|| url.to_owned(), |s| s.endpoint.clone()));
        self.model
            .set(saved.map_or_else(|| model.to_owned(), |s| s.model.clone()));
        self.app
            .set(saved.map(|s| s.app_id.clone()).unwrap_or_default());
        self.key.set(String::new());
    }

    fn values(self, engine: Engine) -> CloudVoice {
        CloudVoice {
            engine,
            endpoint: self.endpoint.get().trim().into(),
            model: self.model.get().trim().into(),
            api_key: self.key.get().trim().into(),
            app_id: self.app.get().trim().into(),
        }
    }

    fn panel(self, volc: bool) -> Element {
        let mut panel = Element::col()
            .width_match()
            .spacing(10)
            .child(row(
                "服务地址",
                Element::text_input(self.endpoint, "wss://…"),
            ))
            .child(row(
                if volc { "资源 ID" } else { "模型" },
                Element::text_input(self.model, ""),
            ));
        if volc {
            panel = panel.child(row(
                "App ID",
                Element::text_input(self.app, "使用 API Key 时留空，旧版鉴权填写 App ID"),
            ));
        }
        panel.child(row(
            "密钥",
            Element::text_input(
                self.key,
                if volc {
                    "API Key 或旧版 Access Token"
                } else {
                    "DashScope API Key"
                },
            )
            .password()
            .reveal_toggle(),
        ))
    }
}

fn row(title: &str, input: Element) -> Element {
    Element::row()
        .width_match()
        .cross(Align::Center)
        .spacing(8)
        .child(Element::label(title).width(80))
        .child(input.weight(1.0))
}

fn save(dir: &Path, mut value: CloudVoice) -> Result<(), &'static str> {
    let bad_url = "请填写完整的 wss:// 服务地址，不要包含用户名、密码或片段";
    let url = url::Url::parse(&value.endpoint).map_err(|_| bad_url)?;
    if !value.endpoint.starts_with("wss://")
        || !url.has_host()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
        || value.endpoint.len() > 2048
        || !value.endpoint.bytes().all(|b| b.is_ascii_graphic())
    {
        return Err(bad_url);
    }
    if value.api_key.is_empty() {
        let previous = CloudVoice::load(dir)
            .ok()
            .filter(|s| {
                s.engine == value.engine && s.endpoint == value.endpoint && s.app_id == value.app_id
            })
            .ok_or("请填写所选服务的密钥")?;
        value.api_key = previous.api_key;
    }
    let valid = |s: &str| s.bytes().all(|b| b.is_ascii_graphic());
    if value.model.is_empty() || value.model.len() > 256 || !valid(&value.model) {
        return Err("请检查模型名称或资源 ID");
    }
    if value.api_key.is_empty()
        || value.api_key.len() > 4096
        || !valid(&value.api_key)
        || value.app_id.len() > 256
        || !valid(&value.app_id)
    {
        return Err("请检查密钥或 App ID");
    }
    let error = "无法保存云服务配置，请检查本机目录权限";
    std::fs::create_dir_all(dir).map_err(|_| error)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(|_| error)?;
    serde_json::to_writer(&mut tmp, &value).map_err(|_| error)?;
    tmp.as_file().sync_all().map_err(|_| error)?;
    tmp.persist(dir.join(FILE)).map_err(|_| error)?;
    Ok(())
}

fn directory() -> Result<std::path::PathBuf, &'static str> {
    crate::user_dir::local_dir_for_mode(crate::mode::get()).ok_or("无法定位本机配置目录")
}

pub fn button(state: &AppState) -> Element {
    let visible = signal(false);
    let selected = signal(0usize);
    let volc = Form::new();
    let ali = Form::new();
    let close = move || {
        volc.key.set(String::new());
        ali.key.set(String::new());
        visible.set(false);
    };
    let save_btn = Element::button("保存配置").small().on_click(move |ctx| {
        let value = if selected.get() == 0 {
            volc.values(Engine::Volc)
        } else {
            ali.values(Engine::Aliyun)
        };
        match directory().and_then(|dir| save(&dir, value)) {
            Ok(()) => {
                close();
                ctx.toast_ok("云服务配置已保存，下次听写生效");
            }
            Err(e) => ctx.toast_err(e),
        }
    });
    let frame = Element::col()
        .width(560)
        .bg_role(Role::Surface)
        .border_role(Role::Border, 1)
        .corner(12.0)
        .child(
            Element::label("云服务配置")
                .font_size(15.0)
                .font_weight(600)
                .padding_xy(20, 16),
        )
        .child(Element::divider())
        .child(
            Element::col()
                .width_match()
                .spacing(12)
                .padding_xy(20, 16)
                .child(row(
                    "服务商",
                    Element::dropdown(vec!["火山引擎".to_owned(), "阿里云".to_owned()], selected),
                ))
                .child(volc.panel(true).visible_when(move || selected.get() == 0))
                .child(ali.panel(false).visible_when(move || selected.get() == 1))
                .child(
                    Element::label("仅保存一套配置。地址和账号未变时，密钥留空可沿用原值。")
                        .fg_role(Role::TextMuted)
                        .font_size(12.0),
                )
                .child(
                    Element::label(
                        "密钥以明文保存在本机。录音和密钥将发送到所填地址，请确认可信。",
                    )
                    .fg_role(Role::Warning)
                    .font_size(12.0),
                ),
        )
        .child(Element::divider())
        .child(
            Element::row()
                .width_match()
                .spacing(8)
                .padding_xy(16, 12)
                .child(Element::leaf().weight(1.0))
                .child(
                    Element::button("取消")
                        .small()
                        .outline_soft()
                        .on_click(move |_| close()),
                )
                .child(save_btn),
        );
    crate::manifest::register_dialog(state, Element::dialog(visible, frame));
    Element::button("配置云服务")
        .small()
        .outline_soft()
        .on_click(move |ctx| {
            let saved = match directory().map(|dir| CloudVoice::load(&dir)) {
                Ok(Ok(s)) => Some(s),
                Ok(Err(e)) if e.kind() == std::io::ErrorKind::NotFound => None,
                _ => {
                    ctx.toast_err("无法读取本机云服务配置，请检查文件格式和权限");
                    return;
                }
            };
            selected.set(usize::from(
                saved.as_ref().is_some_and(|s| s.engine == Engine::Aliyun),
            ));
            volc.reset(Engine::Volc, saved.as_ref());
            ali.reset(Engine::Aliyun, saved.as_ref());
            visible.set(true);
        })
}

#[cfg(test)]
#[path = "voice_cloud_tests.rs"]
mod tests;
