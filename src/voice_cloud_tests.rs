use super::*;

// 两种服务的设置写入后，听写进程可从本机文件读回。只修改模型时可以沿用密钥。
#[test]
fn voice_cloud_save_and_reuse_key() {
    let dir = tempfile::tempdir().unwrap();
    for (engine, url, model, app) in [
        (Engine::Volc, VOLC_URL, VOLC_RESOURCE, "123"),
        (Engine::Aliyun, ALI_URL, ALI_MODEL, ""),
    ] {
        let form = Form::new();
        form.reset(engine, None);
        form.key.set("fixture".into());
        form.app.set(app.into());
        save(dir.path(), form.values(engine)).unwrap();
        let saved = CloudVoice::load(dir.path()).unwrap();
        assert!(saved.engine == engine);
        assert_eq!(saved.endpoint, url);
        assert_eq!(saved.model, model);
        assert_eq!(saved.app_id, app);
        form.reset(engine, Some(&saved));
        assert!(form.key.get().is_empty());
        form.model.set("alternate".into());
        save(dir.path(), form.values(engine)).unwrap();
        let updated = CloudVoice::load(dir.path()).unwrap();
        assert_eq!(updated.api_key, "fixture");
        assert_eq!(updated.model, "alternate");
    }
}
