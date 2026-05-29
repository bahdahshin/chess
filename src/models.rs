use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, FromRow)]
pub struct User {
    pub id: Uuid,
    pub email: String,
}

#[derive(Debug, FromRow)]
pub struct UserWithPassword {
    pub id: Uuid,
    pub password_hash: String,
}

#[derive(Deserialize)]
pub struct SignupForm {
    pub email: String,
    pub password: String,
    pub confirm_password: String,
}

#[derive(Deserialize)]
pub struct LoginForm {
    pub email: String,
    pub password: String,
}

#[derive(Deserialize)]
pub struct MoveRequest {
    pub from: String,
    pub to: String,
    pub promotion: Option<String>,
}

#[derive(Debug, FromRow)]
pub struct GameCoreRow {
    pub id: Uuid,
    pub white_user_id: Uuid,
    pub black_user_id: Option<Uuid>,
    pub board_fen: String,
    pub status: String,
}

#[derive(Debug, FromRow)]
pub struct GameDetailsRow {
    pub id: Uuid,
    pub white_user_id: Uuid,
    pub black_user_id: Option<Uuid>,
    pub board_fen: String,
    pub status: String,
    pub result_reason: Option<String>,
    pub white_email: String,
    pub black_email: Option<String>,
}

#[derive(Debug, FromRow, Serialize)]
pub struct MoveListItem {
    pub ply_number: i32,
    pub uci: String,
    pub player_email: String,
}

#[derive(Serialize)]
pub struct GameStateResponse {
    pub id: Uuid,
    pub board_fen: String,
    pub status: String,
    pub status_label: String,
    pub turn: String,
    pub turn_label: String,
    pub white_email: String,
    pub black_email: Option<String>,
    pub user_color: String,
    pub user_can_move: bool,
    pub moves: Vec<MoveListItem>,
}

#[derive(Serialize)]
pub struct MoveResponse {
    pub ok: bool,
    pub error: Option<String>,
    pub state: Option<GameStateResponse>,
}

#[derive(Debug, FromRow)]
pub struct GameSummaryRow {
    pub id: Uuid,
    pub status: String,
    pub board_fen: String,
    pub white_email: String,
    pub black_email: Option<String>,
    pub last_move: Option<String>,
}

#[derive(Debug)]
pub struct GameSummary {
    pub id: Uuid,
    pub status_label: String,
    pub turn_label: String,
    pub white_email: String,
    pub black_email: Option<String>,
    pub last_move: Option<String>,
}
