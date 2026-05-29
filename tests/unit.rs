use bchess::{
    board_turn, build_uci, game_result_after_move, is_valid_email, normalize_email, status_label,
    summarize_game, turn_label, user_chess_color, user_color_name, validate_signup, GameSummaryRow,
    MoveRequest, STARTING_FEN,
};
use chess::{Board, ChessMove, Color};
use std::str::FromStr;
use uuid::Uuid;

fn move_request(from: &str, to: &str, promotion: Option<&str>) -> MoveRequest {
    MoveRequest {
        from: from.to_string(),
        to: to.to_string(),
        promotion: promotion.map(str::to_string),
    }
}

#[test]
fn normalize_email_trims_and_lowercases() {
    assert_eq!(
        normalize_email("  Player.ONE@Example.COM  "),
        "player.one@example.com"
    );
}

#[test]
fn email_validation_accepts_reasonable_addresses() {
    assert!(is_valid_email("player@example.com"));
    assert!(is_valid_email("first.last+tag@sub.example.co"));
}

#[test]
fn email_validation_rejects_malformed_addresses() {
    assert!(!is_valid_email(""));
    assert!(!is_valid_email("player"));
    assert!(!is_valid_email("@example.com"));
    assert!(!is_valid_email("player@example"));
    assert!(!is_valid_email("player @example.com"));
}

#[test]
fn signup_validation_reports_first_error() {
    assert_eq!(
        validate_signup("bad-email", "short", "different"),
        Some("Enter a valid email address.")
    );
    assert_eq!(
        validate_signup("player@example.com", "short", "short"),
        Some("Use at least 8 characters for your password.")
    );
    assert_eq!(
        validate_signup("player@example.com", "long-enough", "different"),
        Some("The passwords do not match.")
    );
    assert_eq!(
        validate_signup("player@example.com", "long-enough", "long-enough"),
        None
    );
}

#[test]
fn user_color_helpers_identify_players_and_spectators() {
    let white = Uuid::from_u128(1);
    let black = Uuid::from_u128(2);
    let spectator = Uuid::from_u128(3);

    assert_eq!(
        user_chess_color(white, white, Some(black)),
        Some(Color::White)
    );
    assert_eq!(
        user_chess_color(black, white, Some(black)),
        Some(Color::Black)
    );
    assert_eq!(user_chess_color(spectator, white, Some(black)), None);
    assert_eq!(user_color_name(spectator, white, Some(black)), "spectator");
}

#[test]
fn labels_describe_waiting_active_and_finished_games() {
    let after_e4 = Board::default()
        .make_move_new(ChessMove::from_str("e2e4").expect("valid opening move"))
        .to_string();

    assert_eq!(status_label("waiting", None), "Waiting");
    assert_eq!(
        turn_label("waiting", STARTING_FEN, None),
        "Waiting for Black"
    );
    assert_eq!(turn_label("active", STARTING_FEN, None), "White to move");
    assert_eq!(turn_label("active", &after_e4, None), "Black to move");
    assert_eq!(
        turn_label("white_won", STARTING_FEN, Some("Checkmate")),
        "White won by checkmate"
    );
    assert_eq!(
        turn_label("draw", STARTING_FEN, Some("Stalemate")),
        "Stalemate"
    );
    assert_eq!(status_label("cancelled", None), "Cancelled");
    assert_eq!(
        turn_label("cancelled", STARTING_FEN, None),
        "Game cancelled"
    );
    assert_eq!(turn_label("active", "not a fen", None), "Turn unavailable");
}

#[test]
fn board_turn_reads_side_to_move_from_fen() {
    let after_e4 = Board::default()
        .make_move_new(ChessMove::from_str("e2e4").expect("valid opening move"))
        .to_string();

    assert_eq!(board_turn(STARTING_FEN), Some(Color::White));
    assert_eq!(board_turn(&after_e4), Some(Color::Black));
    assert_eq!(board_turn("not a fen"), None);
}

#[test]
fn build_uci_normalizes_basic_move_input() {
    let board = Board::default();
    let request = move_request(" E2 ", " E4 ", None);

    assert_eq!(
        build_uci(&request, &board, Color::White),
        Ok("e2e4".to_string())
    );
}

#[test]
fn build_uci_rejects_invalid_or_wrong_color_sources() {
    let board = Board::default();

    assert_eq!(
        build_uci(&move_request("z9", "e4", None), &board, Color::White),
        Err("Choose a valid source square.".to_string())
    );
    assert_eq!(
        build_uci(&move_request("e7", "e5", None), &board, Color::White),
        Err("Pick one of your pieces.".to_string())
    );
}

#[test]
fn build_uci_defaults_and_validates_promotion_piece() {
    let board =
        Board::from_str("k7/4P3/8/8/8/8/8/7K w - - 0 1").expect("valid promotion test board");

    assert_eq!(
        build_uci(&move_request("e7", "e8", None), &board, Color::White),
        Ok("e7e8q".to_string())
    );
    assert_eq!(
        build_uci(&move_request("e7", "e8", Some("n")), &board, Color::White),
        Ok("e7e8n".to_string())
    );
    assert_eq!(
        build_uci(
            &move_request("e7", "e8", Some("king")),
            &board,
            Color::White
        ),
        Err("Choose a valid promotion piece.".to_string())
    );
}

#[test]
fn game_result_reports_ongoing_stalemate_and_checkmate() {
    let ongoing = Board::default();
    let stalemate =
        Board::from_str("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1").expect("valid stalemate board");
    let checkmate =
        Board::from_str("7k/6Q1/6K1/8/8/8/8/8 b - - 0 1").expect("valid checkmate board");

    assert_eq!(game_result_after_move(&ongoing), ("active", None));
    assert_eq!(
        game_result_after_move(&stalemate),
        ("draw", Some("Stalemate"))
    );
    assert_eq!(
        game_result_after_move(&checkmate),
        ("white_won", Some("Checkmate"))
    );
}

#[test]
fn summarize_game_maps_database_row_to_lobby_model() {
    let row = GameSummaryRow {
        id: Uuid::from_u128(10),
        status: "active".to_string(),
        board_fen: STARTING_FEN.to_string(),
        white_email: "white@example.com".to_string(),
        black_email: Some("black@example.com".to_string()),
        last_move: Some("e2e4".to_string()),
    };

    let summary = summarize_game(row);

    assert_eq!(summary.status_label, "Active");
    assert_eq!(summary.turn_label, "White to move");
    assert_eq!(summary.white_email, "white@example.com");
    assert_eq!(summary.black_email.as_deref(), Some("black@example.com"));
    assert_eq!(summary.last_move.as_deref(), Some("e2e4"));
}
