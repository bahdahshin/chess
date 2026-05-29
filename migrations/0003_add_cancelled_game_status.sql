ALTER TABLE chess_games
DROP CONSTRAINT chess_games_status_check;

ALTER TABLE chess_games
ADD CONSTRAINT chess_games_status_check
CHECK (status IN ('waiting', 'active', 'white_won', 'black_won', 'draw', 'cancelled'));
