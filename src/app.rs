use axum::{
    routing::{get, post},
    Router,
};
use sqlx::{postgres::PgPoolOptions, PgPool};
use std::{env, net::SocketAddr};
use tokio::net::TcpListener;
use tower_http::{services::ServeDir, trace::TraceLayer};
use tracing::info;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

use crate::{
    controllers,
    services::{AuthService, GameService},
};

#[derive(Clone)]
pub struct AppState {
    pub(crate) auth_service: AuthService,
    pub(crate) game_service: GameService,
    pub(crate) cookie_secure: bool,
    pub(crate) session_ttl_days: i64,
}

impl AppState {
    pub fn new(pool: PgPool, cookie_secure: bool, session_ttl_days: i64) -> Self {
        Self {
            auth_service: AuthService::new(pool.clone()),
            game_service: GameService::new(pool),
            cookie_secure,
            session_ttl_days,
        }
    }
}

pub async fn run() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    init_tracing();

    let database_url =
        env::var("DATABASE_URL").expect("DATABASE_URL must be set, for example in .env");
    let bind_addr = env::var("BIND_ADDR").unwrap_or_else(|_| "0.0.0.0:3000".to_string());
    let bind_addr: SocketAddr = bind_addr.parse()?;
    let cookie_secure = parse_bool_env("COOKIE_SECURE").unwrap_or(false);
    let session_ttl_days = env::var("SESSION_TTL_DAYS")
        .ok()
        .and_then(|value| value.parse::<i64>().ok())
        .unwrap_or(7);

    let pool = PgPoolOptions::new()
        .max_connections(10)
        .connect(&database_url)
        .await?;

    sqlx::migrate!("./migrations").run(&pool).await?;

    let app = router(AppState::new(pool, cookie_secure, session_ttl_days));
    let listener = TcpListener::bind(bind_addr).await?;
    info!("listening on http://{bind_addr}");
    axum::serve(listener, app).await?;

    Ok(())
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/", get(controllers::home))
        .route("/health", get(controllers::health))
        .route(
            "/login",
            get(controllers::login_page).post(controllers::login),
        )
        .route(
            "/signup",
            get(controllers::signup_page).post(controllers::signup),
        )
        .route("/logout", post(controllers::logout))
        .route("/dashboard", get(controllers::dashboard))
        .route("/games", post(controllers::create_game))
        .route("/games/:id", get(controllers::game_page))
        .route("/games/:id/join", post(controllers::join_game))
        .route("/games/:id/cancel", post(controllers::cancel_game))
        .route("/games/:id/state", get(controllers::game_state))
        .route("/games/:id/move", post(controllers::make_move))
        .nest_service("/assets", ServeDir::new("assets"))
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

fn parse_bool_env(key: &str) -> Option<bool> {
    env::var(key)
        .ok()
        .map(|value| matches!(value.to_lowercase().as_str(), "1" | "true" | "yes" | "on"))
}

fn init_tracing() {
    let env_filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("bchess=info,tower_http=info"));

    tracing_subscriber::registry()
        .with(env_filter)
        .with(tracing_subscriber::fmt::layer())
        .init();
}
