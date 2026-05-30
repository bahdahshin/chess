export type UserColor = "white" | "black" | "spectator";

export type PieceCode =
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

export type BoardMap = Record<string, PieceCode>;

export type MoveListItem = {
  ply_number: number;
  uci: string;
  player_email: string;
};

export type GameState = {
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

export type MoveResponse = {
  ok: boolean;
  error: string | null;
  state: GameState | null;
};

export type InitialGameData = {
  gameId: string;
  email: string;
  boardFen: string;
  userColor: UserColor;
  statusLabel: string;
  turnLabel: string;
  canCancel: boolean;
};

export const pieces: Record<PieceCode, string> = {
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

export function parseFen(fen: string): BoardMap {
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

export function canSelectPiece(piece: PieceCode | undefined, userColor: UserColor): boolean {
  if (!piece || userColor === "spectator") return false;
  const pieceColor = piece === piece.toUpperCase() ? "white" : "black";
  return pieceColor === userColor;
}

export function isPromotionMove(from: string, to: string, boardFen: string): boolean {
  const board = parseFen(boardFen);
  const piece = board[from];
  return piece?.toLowerCase() === "p" && (to.endsWith("1") || to.endsWith("8"));
}

export function initialState(data: InitialGameData): GameState {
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

export function readInitialDataFromDataset(dataset: DOMStringMap): InitialGameData {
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

export function parseUserColor(value: string | undefined): UserColor {
  if (value === "white" || value === "black") return value;
  return "spectator";
}
