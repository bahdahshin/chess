pub mod app;
pub mod controllers;
pub mod errors;
pub mod models;
pub mod services;
pub mod views;

pub use app::{router, run, AppState};
pub use models::{GameSummary, GameSummaryRow, MoveRequest};
pub use services::{
    board_turn, build_uci, color_name, game_result_after_move, is_valid_email, normalize_email,
    status_label, summarize_game, turn_label, user_chess_color, user_color_name, validate_signup,
    STARTING_FEN,
};
