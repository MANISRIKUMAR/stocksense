use std::env;

#[derive(Clone, Debug)]
pub struct Config {
    pub database_url: String,
    pub server_host: String,
    pub server_port: u16,
    pub jwt_secret: String,
    pub jwt_expires_in_hours: i64,
    pub cors_origins: Vec<String>,
    pub seed_demo_data: bool,
    pub seed_admin_email: String,
    pub seed_admin_password: String,
    pub seed_manager_email: String,
    pub seed_manager_password: String,
    pub ai_provider: String,
    pub ai_api_url: String,
    pub ai_api_key: Option<String>,
    pub ai_model: String,
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        let database_url = env::var("DATABASE_URL")
            .map_err(|_| "DATABASE_URL environment variable is required".to_string())?;

        let server_host = env::var("SERVER_HOST").unwrap_or_else(|_| "0.0.0.0".to_string());
        let server_port = env::var("SERVER_PORT")
            .unwrap_or_else(|_| "8080".to_string())
            .parse::<u16>()
            .map_err(|e| format!("Invalid SERVER_PORT: {e}"))?;

        let jwt_secret = env::var("JWT_SECRET")
            .map_err(|_| "JWT_SECRET environment variable is required".to_string())?;
        if jwt_secret.len() < 32 {
            return Err("JWT_SECRET must be at least 32 characters long".to_string());
        }

        let jwt_expires_in_hours = env::var("JWT_EXPIRES_IN_HOURS")
            .unwrap_or_else(|_| "24".to_string())
            .parse::<i64>()
            .map_err(|e| format!("Invalid JWT_EXPIRES_IN_HOURS: {e}"))?;

        let cors_origins = env::var("CORS_ORIGINS")
            .unwrap_or_else(|_| "http://localhost:5173,http://localhost:3000".to_string())
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();

        let seed_demo_data = env::var("SEED_DEMO_DATA")
            .unwrap_or_else(|_| "false".to_string())
            .eq_ignore_ascii_case("true");

        let seed_admin_email = env::var("SEED_ADMIN_EMAIL")
            .unwrap_or_else(|_| "admin@stocksense.io".to_string());
        let seed_admin_password = env::var("SEED_ADMIN_PASSWORD")
            .unwrap_or_else(|_| "AdminPass123!".to_string());
        let seed_manager_email = env::var("SEED_MANAGER_EMAIL")
            .unwrap_or_else(|_| "manager@stocksense.io".to_string());
        let seed_manager_password = env::var("SEED_MANAGER_PASSWORD")
            .unwrap_or_else(|_| "ManagerPass123!".to_string());

        let ai_provider = env::var("AI_PROVIDER")
            .unwrap_or_else(|_| "openai-compatible".to_string());
        let ai_api_url = env::var("AI_API_URL")
            .unwrap_or_else(|_| "https://api.openai.com/v1/chat/completions".to_string());
        let ai_api_key = env::var("AI_API_KEY")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let ai_model = env::var("AI_MODEL").unwrap_or_else(|_| "gpt-4o-mini".to_string());

        Ok(Self {
            database_url,
            server_host,
            server_port,
            jwt_secret,
            jwt_expires_in_hours,
            cors_origins,
            seed_demo_data,
            seed_admin_email,
            seed_admin_password,
            seed_manager_email,
            seed_manager_password,
            ai_provider,
            ai_api_url,
            ai_api_key,
            ai_model,
        })
    }

    pub fn ai_enabled(&self) -> bool {
        self.ai_api_key.is_some()
    }
}
