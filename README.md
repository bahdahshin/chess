# BChess

A small Rust web app with email sign up, login, logout, PostgreSQL storage, a TypeScript/React chess board, and Docker deployment.

## Run with Docker

```sh
docker compose up --build
```

Open [http://localhost:3000](http://localhost:3000).

The app runs migrations at startup and stores:

- Users with Argon2 password hashes
- Sessions in PostgreSQL, referenced by an HTTP-only cookie
- Chess games and move history in PostgreSQL

After signing in, create a game from the lobby. A second signed-in user can join the open game as Black. Moves are sent from the board UI and validated on the server with a Rust chess rules library before being saved.

## Local Development

Install Rust and PostgreSQL, then copy the example environment:

```sh
cp .env.example .env
```

Start Postgres however you prefer, then run:

```sh
npm install
npm run build
cargo run
```

Run `npm run build` again after editing files in `frontend/`. Docker builds the frontend automatically.

Run frontend unit tests with:

```sh
npm test
```

## Environment

`DATABASE_URL` is required. The other variables are optional:

- `BIND_ADDR`, default `0.0.0.0:3000`
- `COOKIE_SECURE`, default `false`; set to `true` behind HTTPS
- `SESSION_TTL_DAYS`, default `7`
- `RUST_LOG`, default `bchess=info,tower_http=info`
