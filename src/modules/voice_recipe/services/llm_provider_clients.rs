use std::time::Duration;

use serde::de::DeserializeOwned;
use serde_json::json;
use tracing::warn;

pub async fn call_gemini_json<T: DeserializeOwned>(
    api_key: &str,
    model: &str,
    system_prompt: &str,
    transcript: &str,
) -> Result<T, i64> {
    let client = reqwest::Client::builder().timeout(Duration::from_secs(7)).build().map_err(|_| 0i64)?;
    let body = json!({
        "systemInstruction": { "parts": [{ "text": system_prompt }] },
        "contents": [{ "role": "user", "parts": [{ "text": transcript }] }],
        "generationConfig": { "temperature": 0.1, "responseMimeType": "application/json" }
    });

    let endpoints = if api_key.starts_with("AQ.") {
        vec![
            format!("https://aiplatform.googleapis.com/v1/publishers/google/models/{model}:generateContent?key={api_key}"),
            format!("https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent?key={api_key}"),
        ]
    } else {
        vec![format!("https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent?key={api_key}")]
    };

    let mut last_err = 0i64;
    for url in endpoints {
        let resp = match client.post(&url).json(&body).send().await {
            Ok(r) => r,
            Err(e) => {
                warn!(error = %e, "Gemini request error");
                last_err = 25;
                continue;
            }
        };
        let status = resp.status();
        if !status.is_success() {
            last_err = if status.as_u16() == 429 || status.is_server_error() { 60 } else { 0 };
            warn!(%status, "Gemini HTTP non-200");
            continue;
        }
        if let Ok(val) = resp.json::<serde_json::Value>().await {
            let txt = val["candidates"][0]["content"]["parts"][0]["text"].as_str().unwrap_or("");
            if let Ok(parsed) = parse_lenient_json::<T>(txt) {
                return Ok(parsed);
            }
        }
    }
    Err(last_err)
}

pub async fn call_groq_chat_json<T: DeserializeOwned>(
    api_key: &str,
    preferred_model: &str,
    system_prompt: &str,
    transcript: &str,
) -> Result<T, i64> {
    let client = reqwest::Client::builder().timeout(Duration::from_secs(7)).build().map_err(|_| 0i64)?;
    let models = [preferred_model, "llama-3.3-70b-versatile"];
    for m in models {
        let body = json!({
            "model": m,
            "temperature": 0.1,
            "response_format": { "type": "json_object" },
            "messages": [
                { "role": "system", "content": system_prompt },
                { "role": "user", "content": transcript }
            ]
        });
        let resp = client
            .post("https://api.groq.com/openai/v1/chat/completions")
            .bearer_auth(api_key)
            .json(&body)
            .send()
            .await
            .map_err(|_| 30i64)?;
        let status = resp.status();
        if status.is_success() {
            let val: serde_json::Value = resp.json().await.map_err(|_| 0i64)?;
            let txt = val["choices"][0]["message"]["content"].as_str().unwrap_or("");
            if let Ok(parsed) = parse_lenient_json::<T>(txt) {
                return Ok(parsed);
            }
        } else if status.as_u16() == 429 || status.is_server_error() {
            return Err(60);
        }
    }
    Err(0)
}

pub async fn call_cf_llama_json<T: DeserializeOwned>(
    account_id: &str,
    token: &str,
    system_prompt: &str,
    transcript: &str,
) -> Result<T, i64> {
    let client = reqwest::Client::builder().timeout(Duration::from_secs(7)).build().map_err(|_| 0i64)?;
    let url = format!(
        "https://api.cloudflare.com/client/v4/accounts/{account_id}/ai/run/@cf/meta/llama-3.1-8b-instruct-fp8-fast"
    );
    let body = json!({
        "messages": [
            { "role": "system", "content": system_prompt },
            { "role": "user", "content": transcript }
        ],
        "max_tokens": 700
    });
    let resp = client.post(url).bearer_auth(token).json(&body).send().await.map_err(|_| 30i64)?;
    if !resp.status().is_success() {
        return Err(60);
    }
    let val: serde_json::Value = resp.json().await.map_err(|_| 0i64)?;
    let txt = val["result"]["response"].as_str().unwrap_or("");
    parse_lenient_json::<T>(txt).map_err(|_| 0i64)
}

pub fn parse_lenient_json<T: DeserializeOwned>(raw: &str) -> Result<T, ()> {
    let trimmed = raw
        .trim()
        .trim_start_matches("```json")
        .trim_start_matches("```")
        .trim_end_matches("```")
        .trim();
    if let Ok(v) = serde_json::from_str::<T>(trimmed) {
        return Ok(v);
    }
    if let (Some(start), Some(end)) = (trimmed.find('{'), trimmed.rfind('}')) {
        if end > start {
            if let Ok(v) = serde_json::from_str::<T>(&trimmed[start..=end]) {
                return Ok(v);
            }
        }
    }
    Err(())
}
