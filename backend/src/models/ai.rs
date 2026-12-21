use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub struct AiChatRequest {
    pub message: String,
}

#[derive(Debug, Serialize)]
pub struct AiChatResponse {
    pub answer: String,
    pub mode: String, // "llm" or "rule-based"
    pub provider: String,
    pub tools_used: Vec<String>,
    pub data_preview: Option<serde_json::Value>,
}

#[derive(Debug, Serialize)]
pub struct AiStatusResponse {
    pub llm_configured: bool,
    pub mode: String,
    pub provider: String,
    pub model: Option<String>,
    pub available_tools: Vec<String>,
}
