CREATE TABLE chess_games (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    white_user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    black_user_id UUID REFERENCES users(id) ON DELETE CASCADE,
    board_fen TEXT NOT NULL DEFAULT 'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1',
    status TEXT NOT NULL DEFAULT 'waiting' CHECK (
        status IN ('waiting', 'active', 'white_won', 'black_won', 'draw')
    ),
    result_reason TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    completed_at TIMESTAMPTZ
);

CREATE TABLE chess_moves (
    id BIGSERIAL PRIMARY KEY,
    game_id UUID NOT NULL REFERENCES chess_games(id) ON DELETE CASCADE,
    player_user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    ply_number INTEGER NOT NULL,
    uci TEXT NOT NULL,
    board_fen TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (game_id, ply_number)
);

CREATE INDEX chess_games_white_user_id_idx ON chess_games(white_user_id);
CREATE INDEX chess_games_black_user_id_idx ON chess_games(black_user_id);
CREATE INDEX chess_games_status_idx ON chess_games(status);
CREATE INDEX chess_games_updated_at_idx ON chess_games(updated_at DESC);
CREATE INDEX chess_moves_game_id_ply_number_idx ON chess_moves(game_id, ply_number);
