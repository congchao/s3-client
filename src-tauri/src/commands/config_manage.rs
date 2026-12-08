use crate::config::{AppSettings, APP_CONFIG};
use crate::models::OssConfig;
use crate::utils::Oss;
use aws_sdk_s3::error::SdkError;
use aws_smithy_types::error::metadata::ProvideErrorMetadata;
use std::error::Error;

// 配置管理命令
#[tauri::command]
pub async fn config_save(config: OssConfig) -> Result<(), String> {
    let config_id = config.id.clone();
    let mut app_config = APP_CONFIG.lock().map_err(|e| e.to_string())?;
    app_config.update(config).map_err(|e| e.to_string())?;
    Oss::clear_cached_config(&config_id);
    Ok(())
}

#[tauri::command]
pub async fn config_get() -> Result<Vec<OssConfig>, String> {
    let app_config = APP_CONFIG.lock().map_err(|e| e.to_string())?;
    app_config.list().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn config_sort_save(ids: Vec<String>) -> Result<(), String> {
    let mut app_config = APP_CONFIG.lock().map_err(|e| e.to_string())?;
    app_config.update_sort_order(ids).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn settings_get() -> Result<AppSettings, String> {
    let app_config = APP_CONFIG.lock().map_err(|e| e.to_string())?;
    app_config.get_settings().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn settings_save(settings: AppSettings) -> Result<(), String> {
    let app_config = APP_CONFIG.lock().map_err(|e| e.to_string())?;
    app_config
        .save_settings(settings)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn config_delete(id: String) -> Result<(), String> {
    let mut app_config = APP_CONFIG
        .lock()
        .map_err(|e| format!("配置锁错误: {}", e))?;

    match app_config.remove(&id) {
        Ok(()) => {
            Oss::clear_cached_config(&id);
            Ok(())
        }
        Err(e) => Err(e.to_string()),
    }
}

fn describe_sdk_error<E, R>(err: &SdkError<E, R>) -> String
where
    E: ProvideErrorMetadata + Error + 'static,
    R: std::fmt::Debug,
{
    let mut parts: Vec<String> = Vec::new();

    if let Some(code) = err.code() {
        if !code.is_empty() {
            parts.push(code.to_string());
        }
    }

    if let Some(message) = err.message() {
        if !message.is_empty() && message != "Unknown" {
            parts.push(message.to_string());
        }
    }

    let mut source = Error::source(err);
    while let Some(cause) = source {
        let text = cause.to_string();
        if !text.is_empty() && !parts.iter().any(|part| part == &text) {
            parts.push(text);
        }
        source = cause.source();
    }

    if parts.is_empty() {
        err.to_string()
    } else {
        parts.join(" | ")
    }
}

fn describe_boxed_error(err: &(dyn Error + 'static)) -> String {
    let mut parts = vec![err.to_string()];

    let mut source = err.source();
    while let Some(cause) = source {
        let text = cause.to_string();
        if !text.is_empty() && !parts.iter().any(|part| part == &text) {
            parts.push(text);
        }
        source = cause.source();
    }

    if parts.iter().all(|part| part.is_empty()) {
        "未知错误".to_string()
    } else {
        parts.join(" | ")
    }
}

// 连接测试命令
#[tauri::command]
pub async fn config_test(config: OssConfig) -> Result<bool, String> {
    let oss = Oss::new_with_config(&config)
        .map_err(|e| format!("创建 OSS 实例失败: {}", e))?;

    let result: Result<(), String> = if config.bucket.trim().is_empty() {
        oss.list_buckets()
            .await
            .map(|_| ())
            .map_err(|e| describe_boxed_error(e.as_ref()))
    } else {
        oss.list_objects(&config.bucket, Some(""), Some(1), None)
            .await
            .map(|_| ())
            .map_err(|e| describe_sdk_error(&e))
    };

    match result {
        Ok(_) => {
            println!("连接测试成功: {}", config.name);
            Ok(true)
        }
        Err(detail) => {
            println!("连接测试失败: {}({}) - {}", config.name, config.endpoint, detail);
            Err(format!("连接测试失败: {}", detail))
        }
    }
}
