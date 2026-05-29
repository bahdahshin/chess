use askama::Template;
use axum::{
    http::StatusCode,
    response::{Html, IntoResponse, Response},
};
use uuid::Uuid;

use crate::models::GameSummary;

#[derive(Template)]
#[template(path = "login.html")]
pub struct LoginTemplate<'a> {
    pub email: &'a str,
    pub error: Option<&'a str>,
}

#[derive(Template)]
#[template(path = "signup.html")]
pub struct SignupTemplate<'a> {
    pub email: &'a str,
    pub error: Option<&'a str>,
}

#[derive(Template)]
#[template(path = "dashboard.html")]
pub struct DashboardTemplate {
    pub email: String,
    pub your_games: Vec<GameSummary>,
    pub open_games: Vec<GameSummary>,
    pub has_your_games: bool,
    pub has_open_games: bool,
}

#[derive(Template)]
#[template(path = "game.html")]
pub struct GameTemplate {
    pub game_id: Uuid,
    pub email: String,
    pub white_email: String,
    pub black_email: Option<String>,
    pub status_label: String,
    pub turn_label: String,
    pub user_color: String,
    pub board_fen: String,
    pub can_join: bool,
    pub can_cancel: bool,
}

pub struct HtmlTemplate<T>(pub T);

impl<T> IntoResponse for HtmlTemplate<T>
where
    T: Template,
{
    fn into_response(self) -> Response {
        match self.0.render() {
            Ok(html) => Html(html).into_response(),
            Err(error) => {
                tracing::error!(%error, "failed to render template");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "The page could not be rendered.",
                )
                    .into_response()
            }
        }
    }
}
