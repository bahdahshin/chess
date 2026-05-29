use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use chess::{Board, BoardStatus, ChessMove, Color, MoveGen, Piece, Square};
use chrono::{Duration as ChronoDuration, Utc};
use rand::RngCore;
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use std::str::FromStr;
use uuid::Uuid;

use crate::{
    errors::AppError,
    models::{
        GameCoreRow, GameDetailsRow, GameStateResponse, GameSummary, GameSummaryRow, MoveListItem,
        MoveRequest, User, UserWithPassword,
    },
};

pub const SESSION_COOKIE: &str = "bchess_session";
pub const STARTING_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

#[derive(Clone)]
pub struct AuthService {
    pool: PgPool,
}

impl AuthService {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn current_user(
        &self,
        session_token: Option<&str>,
    ) -> Result<Option<User>, AppError> {
        let Some(token) = session_token else {
            return Ok(None);
        };

        let token_hash = hash_session_token(token);
        let user = sqlx::query_as::<_, User>(
            r#"
            SELECT users.id, users.email
            FROM users
            JOIN sessions ON sessions.user_id = users.id
            WHERE sessions.token_hash = $1 AND sessions.expires_at > now()
            "#,
        )
        .bind(token_hash)
        .fetch_optional(&self.pool)
        .await?;

        Ok(user)
    }

    pub async fn register_user(
        &self,
        email: &str,
        password: &str,
    ) -> Result<Result<User, &'static str>, AppError> {
        let password_hash = hash_password(password)?;
        let insert_result = sqlx::query_as::<_, User>(
            "INSERT INTO users (email, password_hash) VALUES ($1, $2) RETURNING id, email",
        )
        .bind(email)
        .bind(password_hash)
        .fetch_one(&self.pool)
        .await;

        match insert_result {
            Ok(user) => Ok(Ok(user)),
            Err(sqlx::Error::Database(error)) if error.constraint() == Some("users_email_key") => {
                Ok(Err("An account already exists for that email."))
            }
            Err(error) => Err(error.into()),
        }
    }

    pub async fn authenticate(
        &self,
        email: &str,
        password: &str,
    ) -> Result<Option<User>, AppError> {
        let user = sqlx::query_as::<_, UserWithPassword>(
            "SELECT id, password_hash FROM users WHERE email = $1",
        )
        .bind(email)
        .fetch_optional(&self.pool)
        .await?;

        let Some(user) = user else {
            return Ok(None);
        };

        if !verify_password(password, &user.password_hash)? {
            return Ok(None);
        }

        Ok(Some(User {
            id: user.id,
            email: email.to_string(),
        }))
    }

    pub async fn create_session(&self, user_id: Uuid, ttl_days: i64) -> Result<String, AppError> {
        let token = generate_session_token();
        let token_hash = hash_session_token(&token);
        let expires_at = Utc::now() + ChronoDuration::days(ttl_days);

        sqlx::query("INSERT INTO sessions (token_hash, user_id, expires_at) VALUES ($1, $2, $3)")
            .bind(token_hash)
            .bind(user_id)
            .bind(expires_at)
            .execute(&self.pool)
            .await?;

        Ok(token)
    }

    pub async fn delete_session(&self, token: &str) -> Result<(), AppError> {
        let token_hash = hash_session_token(token);
        sqlx::query("DELETE FROM sessions WHERE token_hash = $1")
            .bind(token_hash)
            .execute(&self.pool)
            .await?;

        Ok(())
    }
}

#[derive(Clone)]
pub struct GameService {
    pool: PgPool,
}

impl GameService {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn create_game(&self, user_id: Uuid) -> Result<Uuid, AppError> {
        let game_id = sqlx::query_scalar(
            "INSERT INTO chess_games (white_user_id, board_fen) VALUES ($1, $2) RETURNING id",
        )
        .bind(user_id)
        .bind(STARTING_FEN)
        .fetch_one(&self.pool)
        .await?;

        Ok(game_id)
    }

    pub async fn join_game(&self, user_id: Uuid, game_id: Uuid) -> Result<(), AppError> {
        sqlx::query(
            r#"
            UPDATE chess_games
            SET black_user_id = $1, status = 'active', updated_at = now()
            WHERE id = $2
              AND white_user_id <> $1
              AND black_user_id IS NULL
              AND status = 'waiting'
            "#,
        )
        .bind(user_id)
        .bind(game_id)
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    pub async fn cancel_game(&self, user_id: Uuid, game_id: Uuid) -> Result<bool, AppError> {
        let result = sqlx::query(
            r#"
            UPDATE chess_games
            SET status = 'cancelled',
                result_reason = 'Cancelled',
                updated_at = now(),
                completed_at = now()
            WHERE id = $1
              AND status IN ('waiting', 'active')
              AND (white_user_id = $2 OR black_user_id = $2)
            "#,
        )
        .bind(game_id)
        .bind(user_id)
        .execute(&self.pool)
        .await?;

        Ok(result.rows_affected() > 0)
    }

    pub async fn load_user_games(&self, user_id: Uuid) -> Result<Vec<GameSummary>, AppError> {
        let rows = sqlx::query_as::<_, GameSummaryRow>(
            r#"
            SELECT
                chess_games.id,
                chess_games.status,
                chess_games.board_fen,
                white_users.email AS white_email,
                black_users.email AS black_email,
                (
                    SELECT chess_moves.uci
                    FROM chess_moves
                    WHERE chess_moves.game_id = chess_games.id
                    ORDER BY chess_moves.ply_number DESC
                    LIMIT 1
                ) AS last_move
            FROM chess_games
            JOIN users AS white_users ON white_users.id = chess_games.white_user_id
            LEFT JOIN users AS black_users ON black_users.id = chess_games.black_user_id
            WHERE chess_games.white_user_id = $1 OR chess_games.black_user_id = $1
            ORDER BY chess_games.updated_at DESC
            LIMIT 20
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.into_iter().map(summarize_game).collect())
    }

    pub async fn load_open_games(&self, user_id: Uuid) -> Result<Vec<GameSummary>, AppError> {
        let rows = sqlx::query_as::<_, GameSummaryRow>(
            r#"
            SELECT
                chess_games.id,
                chess_games.status,
                chess_games.board_fen,
                white_users.email AS white_email,
                black_users.email AS black_email,
                NULL::TEXT AS last_move
            FROM chess_games
            JOIN users AS white_users ON white_users.id = chess_games.white_user_id
            LEFT JOIN users AS black_users ON black_users.id = chess_games.black_user_id
            WHERE chess_games.status = 'waiting'
              AND chess_games.white_user_id <> $1
            ORDER BY chess_games.created_at DESC
            LIMIT 20
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.into_iter().map(summarize_game).collect())
    }

    pub async fn load_game_details(
        &self,
        game_id: Uuid,
    ) -> Result<Option<GameDetailsRow>, AppError> {
        let game = sqlx::query_as::<_, GameDetailsRow>(
            r#"
            SELECT
                chess_games.id,
                chess_games.white_user_id,
                chess_games.black_user_id,
                chess_games.board_fen,
                chess_games.status,
                chess_games.result_reason,
                white_users.email AS white_email,
                black_users.email AS black_email
            FROM chess_games
            JOIN users AS white_users ON white_users.id = chess_games.white_user_id
            LEFT JOIN users AS black_users ON black_users.id = chess_games.black_user_id
            WHERE chess_games.id = $1
            "#,
        )
        .bind(game_id)
        .fetch_optional(&self.pool)
        .await?;

        Ok(game)
    }

    pub async fn build_game_state(
        &self,
        game: &GameDetailsRow,
        user_id: Uuid,
    ) -> Result<GameStateResponse, AppError> {
        let moves = sqlx::query_as::<_, MoveListItem>(
            r#"
            SELECT chess_moves.ply_number, chess_moves.uci, users.email AS player_email
            FROM chess_moves
            JOIN users ON users.id = chess_moves.player_user_id
            WHERE chess_moves.game_id = $1
            ORDER BY chess_moves.ply_number ASC
            "#,
        )
        .bind(game.id)
        .fetch_all(&self.pool)
        .await?;

        let user_color = user_color_name(user_id, game.white_user_id, game.black_user_id);
        let turn = board_turn(&game.board_fen)
            .map(color_name)
            .unwrap_or("unknown")
            .to_string();
        let user_can_move = game.status == "active"
            && user_color == turn
            && game.black_user_id.is_some()
            && user_color != "spectator";

        Ok(GameStateResponse {
            id: game.id,
            board_fen: game.board_fen.clone(),
            status: game.status.clone(),
            status_label: status_label(&game.status, game.result_reason.as_deref()),
            turn,
            turn_label: turn_label(&game.status, &game.board_fen, game.result_reason.as_deref()),
            white_email: game.white_email.clone(),
            black_email: game.black_email.clone(),
            user_color: user_color.to_string(),
            user_can_move,
            moves,
        })
    }

    pub async fn apply_move(
        &self,
        user_id: Uuid,
        game_id: Uuid,
        payload: MoveRequest,
    ) -> Result<Result<(), String>, AppError> {
        let mut tx = self.pool.begin().await?;

        let game = sqlx::query_as::<_, GameCoreRow>(
            r#"
            SELECT id, white_user_id, black_user_id, board_fen, status
            FROM chess_games
            WHERE id = $1
            FOR UPDATE
            "#,
        )
        .bind(game_id)
        .fetch_optional(&mut *tx)
        .await?;

        let Some(game) = game else {
            return Ok(Err("Game not found.".to_string()));
        };

        if game.status != "active" {
            return Ok(Err(match game.status.as_str() {
                "waiting" => "This game is waiting for Black to join.".to_string(),
                _ => "This game has already finished.".to_string(),
            }));
        }

        let Some(player_color) = user_chess_color(user_id, game.white_user_id, game.black_user_id)
        else {
            return Ok(Err(
                "Only the two players can move in this game.".to_string()
            ));
        };

        let board = match Board::from_str(&game.board_fen) {
            Ok(board) => board,
            Err(_) => return Ok(Err("The saved board state is invalid.".to_string())),
        };

        if board.side_to_move() != player_color {
            return Ok(Err("It is not your turn.".to_string()));
        }

        let uci = match build_uci(&payload, &board, player_color) {
            Ok(uci) => uci,
            Err(error) => return Ok(Err(error)),
        };

        let chess_move = match ChessMove::from_str(&uci) {
            Ok(chess_move) => chess_move,
            Err(_) => return Ok(Err("That move is not valid.".to_string())),
        };

        if !MoveGen::new_legal(&board).any(|legal_move| legal_move == chess_move) {
            return Ok(Err("That move is not legal.".to_string()));
        }

        let next_board = board.make_move_new(chess_move);
        let next_board_fen = next_board.to_string();
        let (next_status, result_reason) = game_result_after_move(&next_board);
        let ply_number: i32 = sqlx::query_scalar(
            r#"
            SELECT (COALESCE(MAX(ply_number), 0) + 1)::INT
            FROM chess_moves
            WHERE game_id = $1
            "#,
        )
        .bind(game.id)
        .fetch_one(&mut *tx)
        .await?;

        sqlx::query(
            r#"
            INSERT INTO chess_moves (game_id, player_user_id, ply_number, uci, board_fen)
            VALUES ($1, $2, $3, $4, $5)
            "#,
        )
        .bind(game.id)
        .bind(user_id)
        .bind(ply_number)
        .bind(&uci)
        .bind(&next_board_fen)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            r#"
            UPDATE chess_games
            SET board_fen = $1,
                status = $2,
                result_reason = $3,
                updated_at = now(),
                completed_at = CASE WHEN $2 = 'active' THEN NULL ELSE now() END
            WHERE id = $4
            "#,
        )
        .bind(next_board_fen)
        .bind(next_status)
        .bind(result_reason)
        .bind(game.id)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(Ok(()))
    }
}

pub fn summarize_game(row: GameSummaryRow) -> GameSummary {
    GameSummary {
        id: row.id,
        status_label: status_label(&row.status, None),
        turn_label: turn_label(&row.status, &row.board_fen, None),
        white_email: row.white_email,
        black_email: row.black_email,
        last_move: row.last_move,
    }
}

pub fn status_label(status: &str, _result_reason: Option<&str>) -> String {
    match status {
        "waiting" => "Waiting".to_string(),
        "active" => "Active".to_string(),
        "white_won" => "White won".to_string(),
        "black_won" => "Black won".to_string(),
        "draw" => "Draw".to_string(),
        "cancelled" => "Cancelled".to_string(),
        _ => "Unknown".to_string(),
    }
}

pub fn turn_label(status: &str, board_fen: &str, result_reason: Option<&str>) -> String {
    match status {
        "waiting" => "Waiting for Black".to_string(),
        "active" => match board_turn(board_fen) {
            Some(Color::White) => "White to move".to_string(),
            Some(Color::Black) => "Black to move".to_string(),
            None => "Turn unavailable".to_string(),
        },
        "white_won" => match result_reason {
            Some(reason) => format!("White won by {}", reason.to_lowercase()),
            None => "White won".to_string(),
        },
        "black_won" => match result_reason {
            Some(reason) => format!("Black won by {}", reason.to_lowercase()),
            None => "Black won".to_string(),
        },
        "draw" => result_reason.unwrap_or("Draw").to_string(),
        "cancelled" => "Game cancelled".to_string(),
        _ => "Status unavailable".to_string(),
    }
}

pub fn board_turn(board_fen: &str) -> Option<Color> {
    Board::from_str(board_fen)
        .ok()
        .map(|board| board.side_to_move())
}

pub fn user_color_name(
    user_id: Uuid,
    white_user_id: Uuid,
    black_user_id: Option<Uuid>,
) -> &'static str {
    match user_chess_color(user_id, white_user_id, black_user_id) {
        Some(Color::White) => "white",
        Some(Color::Black) => "black",
        None => "spectator",
    }
}

pub fn user_chess_color(
    user_id: Uuid,
    white_user_id: Uuid,
    black_user_id: Option<Uuid>,
) -> Option<Color> {
    if user_id == white_user_id {
        Some(Color::White)
    } else if black_user_id == Some(user_id) {
        Some(Color::Black)
    } else {
        None
    }
}

pub fn color_name(color: Color) -> &'static str {
    match color {
        Color::White => "white",
        Color::Black => "black",
    }
}

pub fn build_uci(
    payload: &MoveRequest,
    board: &Board,
    player_color: Color,
) -> Result<String, String> {
    let from = payload.from.trim().to_lowercase();
    let to = payload.to.trim().to_lowercase();
    let source =
        Square::from_str(&from).map_err(|_| "Choose a valid source square.".to_string())?;
    let _dest = Square::from_str(&to).map_err(|_| "Choose a valid target square.".to_string())?;

    if board.color_on(source) != Some(player_color) {
        return Err("Pick one of your pieces.".to_string());
    }

    let mut uci = format!("{from}{to}");
    if board.piece_on(source) == Some(Piece::Pawn) && (to.ends_with('1') || to.ends_with('8')) {
        let promotion = payload
            .promotion
            .as_deref()
            .unwrap_or("q")
            .trim()
            .to_lowercase();
        let promotion = match promotion.as_str() {
            "q" | "r" | "b" | "n" => promotion,
            _ => return Err("Choose a valid promotion piece.".to_string()),
        };
        uci.push_str(&promotion);
    }

    Ok(uci)
}

pub fn game_result_after_move(board: &Board) -> (&'static str, Option<&'static str>) {
    match board.status() {
        BoardStatus::Ongoing => ("active", None),
        BoardStatus::Stalemate => ("draw", Some("Stalemate")),
        BoardStatus::Checkmate => match board.side_to_move() {
            Color::White => ("black_won", Some("Checkmate")),
            Color::Black => ("white_won", Some("Checkmate")),
        },
    }
}

pub fn normalize_email(email: &str) -> String {
    email.trim().to_lowercase()
}

pub fn validate_signup<'a>(
    email: &str,
    password: &'a str,
    confirm_password: &str,
) -> Option<&'a str> {
    if !is_valid_email(email) {
        return Some("Enter a valid email address.");
    }

    if password.len() < 8 {
        return Some("Use at least 8 characters for your password.");
    }

    if password != confirm_password {
        return Some("The passwords do not match.");
    }

    None
}

pub fn is_valid_email(email: &str) -> bool {
    let Some((local, domain)) = email.split_once('@') else {
        return false;
    };

    !local.is_empty()
        && !domain.is_empty()
        && domain.contains('.')
        && email.len() <= 254
        && !email.contains(char::is_whitespace)
}

fn hash_password(password: &str) -> Result<String, argon2::password_hash::Error> {
    let salt = SaltString::generate(&mut OsRng);
    Ok(Argon2::default()
        .hash_password(password.as_bytes(), &salt)?
        .to_string())
}

fn verify_password(
    password: &str,
    password_hash: &str,
) -> Result<bool, argon2::password_hash::Error> {
    let parsed_hash = PasswordHash::new(password_hash)?;
    Ok(Argon2::default()
        .verify_password(password.as_bytes(), &parsed_hash)
        .is_ok())
}

fn generate_session_token() -> String {
    let mut bytes = [0_u8; 32];
    OsRng.fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

fn hash_session_token(token: &str) -> String {
    let digest = Sha256::digest(token.as_bytes());
    URL_SAFE_NO_PAD.encode(digest)
}
