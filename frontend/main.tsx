import React, { useCallback, useEffect, useMemo, useState } from "react";
import { createRoot } from "react-dom/client";

import {
  canSelectPiece,
  initialState,
  isPromotionMove,
  parseFen,
  pieces,
  readInitialDataFromDataset,
  type BoardMap,
  type GameState,
  type InitialGameData,
  type MoveListItem,
  type MoveResponse,
  type PieceCode,
  type UserColor,
} from "./chess";

function GameApp({ data }: { data: InitialGameData }) {
  const [state, setState] = useState<GameState>(() => initialState(data));
  const [selectedSquare, setSelectedSquare] = useState<string | null>(null);
  const [promotion, setPromotion] = useState("q");
  const [moveError, setMoveError] = useState<string | null>(null);

  const board = useMemo(() => parseFen(state.board_fen), [state.board_fen]);
  const userColor = state.user_color || data.userColor;
  const canCancel =
    data.canCancel && (state.status === "waiting" || state.status === "active");

  const refreshState = useCallback(async () => {
    const response = await fetch(`/games/${data.gameId}/state`);
    if (!response.ok) return;
    setState(await response.json());
  }, [data.gameId]);

  useEffect(() => {
    void refreshState();
    const timer = window.setInterval(() => {
      void refreshState();
    }, 2000);
    return () => window.clearInterval(timer);
  }, [refreshState]);

  async function submitMove(from: string, to: string) {
    const payload: { from: string; to: string; promotion?: string } = { from, to };

    if (isPromotionMove(from, to, state.board_fen)) {
      payload.promotion = promotion;
    }

    const response = await fetch(`/games/${data.gameId}/move`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload),
    });

    if (!response.ok) {
      setMoveError("Move failed.");
      return;
    }

    const result = (await response.json()) as MoveResponse;
    if (!result.ok) {
      setMoveError(result.error || "Move failed.");
      return;
    }

    if (result.state) {
      setState(result.state);
    }
  }

  function handleSquareClick(square: string, piece: PieceCode | undefined) {
    setMoveError(null);

    if (!state.user_can_move) return;

    if (!selectedSquare) {
      if (canSelectPiece(piece, userColor)) {
        setSelectedSquare(square);
      }
      return;
    }

    if (selectedSquare === square) {
      setSelectedSquare(null);
      return;
    }

    void submitMove(selectedSquare, square);
    setSelectedSquare(null);
  }

  return (
    <>
      <ChessBoard
        board={board}
        userColor={userColor}
        selectedSquare={selectedSquare}
        onSquareClick={handleSquareClick}
      />

      <aside className="game-sidebar" aria-label="Game details">
        <dl className="game-facts">
          <div>
            <dt>Signed in</dt>
            <dd>{data.email}</dd>
          </div>
          <div>
            <dt>Your side</dt>
            <dd>{userColor}</dd>
          </div>
          <div>
            <dt>Status</dt>
            <dd>{state.status_label}</dd>
          </div>
          <div>
            <dt>Turn</dt>
            <dd>{state.turn_label}</dd>
          </div>
        </dl>

        {canCancel && (
          <form className="sidebar-action" method="post" action={`/games/${data.gameId}/cancel`}>
            <button className="danger-button" type="submit">
              Cancel game
            </button>
          </form>
        )}

        <label className="promotion-label" htmlFor="promotion">
          Promotion
        </label>
        <select
          id="promotion"
          className="promotion-select"
          value={promotion}
          onChange={(event) => setPromotion(event.target.value)}
        >
          <option value="q">Queen</option>
          <option value="r">Rook</option>
          <option value="b">Bishop</option>
          <option value="n">Knight</option>
        </select>

        {moveError && (
          <p className="move-error" role="alert">
            {moveError}
          </p>
        )}

        <MoveList moves={state.moves} />
      </aside>
    </>
  );
}

function ChessBoard({
  board,
  userColor,
  selectedSquare,
  onSquareClick,
}: {
  board: BoardMap;
  userColor: UserColor;
  selectedSquare: string | null;
  onSquareClick: (square: string, piece: PieceCode | undefined) => void;
}) {
  const files = userColor === "black" ? "hgfedcba".split("") : "abcdefgh".split("");
  const ranks = userColor === "black" ? [1, 2, 3, 4, 5, 6, 7, 8] : [8, 7, 6, 5, 4, 3, 2, 1];

  return (
    <div className="chess-board" aria-label="Chess board">
      {ranks.flatMap((rank, rankIndex) =>
        files.map((file, fileIndex) => {
          const square = `${file}${rank}`;
          const piece = board[square];
          const isLight = (fileIndex + rankIndex) % 2 === 0;
          const className = [
            "board-square",
            isLight ? "light-square" : "dark-square",
            square === selectedSquare ? "selected-square" : "",
          ]
            .filter(Boolean)
            .join(" ");

          return (
            <button
              key={square}
              type="button"
              className={className}
              aria-label={square}
              onClick={() => onSquareClick(square, piece)}
            >
              {piece && (
                <span
                  className={`piece ${
                    piece === piece.toUpperCase() ? "white-piece" : "black-piece"
                  }`}
                >
                  {pieces[piece]}
                </span>
              )}
            </button>
          );
        }),
      )}
    </div>
  );
}

function MoveList({ moves }: { moves: MoveListItem[] }) {
  return (
    <ol className="move-list">
      {moves.map((move) => (
        <li key={move.ply_number}>
          <span>{move.ply_number}.</span>
          <strong>{move.uci}</strong>
          <span>{move.player_email}</span>
        </li>
      ))}
    </ol>
  );
}

const rootElement = document.querySelector<HTMLElement>("#game-root");

if (rootElement) {
  createRoot(rootElement).render(
    <GameApp data={readInitialDataFromDataset(rootElement.dataset)} />,
  );
}
