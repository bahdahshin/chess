import { describe, expect, it } from "vitest";

import {
  canSelectPiece,
  initialState,
  isPromotionMove,
  parseFen,
  parseUserColor,
  readInitialDataFromDataset,
} from "./chess";

const startingFen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

describe("parseFen", () => {
  it("maps FEN pieces to board squares", () => {
    const board = parseFen(startingFen);

    expect(board.a8).toBe("r");
    expect(board.e8).toBe("k");
    expect(board.e1).toBe("K");
    expect(board.h2).toBe("P");
    expect(board.e4).toBeUndefined();
  });

  it("handles empty ranks and sparse positions", () => {
    const board = parseFen("k7/4P3/8/8/8/8/8/7K w - - 0 1");

    expect(board.a8).toBe("k");
    expect(board.e7).toBe("P");
    expect(board.h1).toBe("K");
    expect(Object.keys(board)).toHaveLength(3);
  });
});

describe("canSelectPiece", () => {
  it("allows players to select only their own pieces", () => {
    expect(canSelectPiece("P", "white")).toBe(true);
    expect(canSelectPiece("p", "white")).toBe(false);
    expect(canSelectPiece("p", "black")).toBe(true);
    expect(canSelectPiece("P", "black")).toBe(false);
  });

  it("rejects empty squares and spectators", () => {
    expect(canSelectPiece(undefined, "white")).toBe(false);
    expect(canSelectPiece("P", "spectator")).toBe(false);
  });
});

describe("isPromotionMove", () => {
  it("detects pawn moves to a promotion rank", () => {
    const boardFen = "k7/4P3/8/8/8/8/8/7K w - - 0 1";

    expect(isPromotionMove("e7", "e8", boardFen)).toBe(true);
  });

  it("ignores non-pawns and pawn moves away from promotion ranks", () => {
    expect(isPromotionMove("h1", "h8", "k7/4P3/8/8/8/8/8/7K w - - 0 1")).toBe(false);
    expect(isPromotionMove("e2", "e4", startingFen)).toBe(false);
  });
});

describe("initial game data helpers", () => {
  it("normalizes invalid user colors to spectator", () => {
    expect(parseUserColor("white")).toBe("white");
    expect(parseUserColor("black")).toBe("black");
    expect(parseUserColor("purple")).toBe("spectator");
    expect(parseUserColor(undefined)).toBe("spectator");
  });

  it("reads initial data from template dataset values", () => {
    const data = readInitialDataFromDataset({
      gameId: "game-1",
      email: "player@example.com",
      boardFen: startingFen,
      userColor: "white",
      statusLabel: "Active",
      turnLabel: "White to move",
      canCancel: "true",
    } as DOMStringMap);

    expect(data).toEqual({
      gameId: "game-1",
      email: "player@example.com",
      boardFen: startingFen,
      userColor: "white",
      statusLabel: "Active",
      turnLabel: "White to move",
      canCancel: true,
    });
  });

  it("builds the initial React state before the first poll returns", () => {
    const state = initialState({
      gameId: "game-1",
      email: "player@example.com",
      boardFen: startingFen,
      userColor: "black",
      statusLabel: "Waiting",
      turnLabel: "Waiting for Black",
      canCancel: false,
    });

    expect(state).toMatchObject({
      id: "game-1",
      board_fen: startingFen,
      status: "unknown",
      status_label: "Waiting",
      turn: "unknown",
      turn_label: "Waiting for Black",
      user_color: "black",
      user_can_move: false,
      moves: [],
    });
  });
});
