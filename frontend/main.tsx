import React, { useCallback, useEffect, useMemo, useState } from "react";
import { createRoot } from "react-dom/client";

type UserColor = "white" | "black" | "spectator";
type PieceCode =
  | "K"
  | "Q"
  | "R"
  | "B"
  | "N"
  | "P"
  | "k"
  | "q"
  | "r"
  | "b"
  | "n"
  | "p";

type BoardMap = Record<string, PieceCode>;

type MoveListItem = {
  ply_number: number;
  uci: string;
  player_email: string;
};

type GameState = {
  id: string;
  board_fen: string;
  status: string;
  status_label: string;
  turn: string;
  turn_label: string;
  white_email: string;
  black_email: string | null;
  user_color: UserColor;
  user_can_move: boolean;
  moves: MoveListItem[];
};

type MoveResponse = {
  ok: boolean;
  error: string | null;
  state: GameState | null;
};

type InitialGameData = {
  gameId: string;
  email: string;
  boardFen: string;
  userColor: UserColor;
  statusLabel: string;
  turnLabel: string;
  canCancel: boolean;
};

const pieces: Record<PieceCode, string> = {
  K: "♔",
  Q: "♕",
  R: "♖",
  B: "♗",
  N: "♘",
  P: "♙",
  k: "♚",
  q: "♛",
  r: "♜",
  b: "♝",
  n: "♞",
  p: "♟",
};

function parseFen(fen: string): BoardMap {
  const board: BoardMap = {};
  const rows = fen.split(" ")[0]?.split("/") ?? [];

  rows.forEach((row, rowIndex) => {
    let fileIndex = 0;
    const rank = 8 - rowIndex;

    for (const char of row) {
      if (/\d/.test(char)) {
        fileIndex += Number(char);
      } else {
        const file = "abcdefgh"[fileIndex];
        board[`${file}${rank}`] = char as PieceCode;
        fileIndex += 1;
      }
    }
  });

  return board;
}

function canSelectPiece(piece: PieceCode | undefined, userColor: UserColor): boolean {
  if (!piece || userColor === "spectator") return false;
  const pieceColor = piece === piece.toUpperCase() ? "white" : "black";
  return pieceColor === userColor;
}

function isPromotionMove(from: string, to: string, boardFen: string): boolean {
  const board = parseFen(boardFen);
  const piece = board[from];
  return piece?.toLowerCase() === "p" && (to.endsWith("1") || to.endsWith("8"));
}

function initialState(data: InitialGameData): GameState {
  return {
    id: data.gameId,
    board_fen: data.boardFen,
    status: "unknown",
    status_label: data.statusLabel,
    turn: "unknown",
    turn_label: data.turnLabel,
    white_email: "",
    black_email: null,
    user_color: data.userColor,
    user_can_move: false,
    moves: [],
  };
}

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

function readInitialData(root: HTMLElement): InitialGameData {
  const { dataset } = root;
  return {
    gameId: dataset.gameId ?? "",
    email: dataset.email ?? "",
    boardFen: dataset.boardFen ?? "",
    userColor: parseUserColor(dataset.userColor),
    statusLabel: dataset.statusLabel ?? "",
    turnLabel: dataset.turnLabel ?? "",
    canCancel: dataset.canCancel === "true",
  };
}

function parseUserColor(value: string | undefined): UserColor {
  if (value === "white" || value === "black") return value;
  return "spectator";
}

const rootElement = document.querySelector<HTMLElement>("#game-root");

if (rootElement) {
  createRoot(rootElement).render(<GameApp data={readInitialData(rootElement)} />);
}
