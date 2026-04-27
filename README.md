# gpt-copy-v2

PROJECT_RULES_STATUS: approved
PROJECT_RULES_DIGEST: 866b530acc08b6f9cad19c70409f2f92da6a0fe0d56196adb9a0808ac57b322e
PROJECT_RULES_READ: yes

ChatGPT-style local app generated through CodeDungeon.

## Layout

- `backend/`: Rust 2024 Axum API with SQLite persistence and server-side OpenRouter calls.
- `frontend/`: Next.js App Router UI with chat sidebar, transcript, composer, streaming UI, and tests.
- `.codedungeon/`: CodeDungeon run state, tasks, reviews, QA records, and reports.

## Environment

Copy `.env.example` to `.env` for local development. Never commit real values.

```dotenv
OPENROUTER_API_KEY=
OPENROUTER_MODEL=openrouter/free
DATABASE_URL=sqlite://gpt-copy.db
BACKEND_PORT=8080
FRONTEND_ORIGIN=http://localhost:3000
NEXT_PUBLIC_API_BASE_URL=http://localhost:8080
```

`OPENROUTER_API_KEY` is required only for live provider calls. Tests use fake or mocked provider behavior.

## Backend

```powershell
Set-Location backend
cargo run
```

Expected API:

- `GET /health`
- `GET /api/conversations`
- `POST /api/conversations`
- `GET /api/conversations/:id/messages`
- `POST /api/chat`
- `POST /api/chat/stream`

Backend checks:

```powershell
Set-Location backend
cargo fmt --check
cargo test
cargo build
```

## Frontend

```powershell
Set-Location frontend
npm install
npm run dev
```

Frontend checks:

```powershell
Set-Location frontend
npm run lint
npm run typecheck
npm test
npm run build
npm run test:e2e
```

## Local Run

Start the backend first, then the frontend. The backend binds to `127.0.0.1` by default and allows browser requests from `FRONTEND_ORIGIN`. The frontend reads `NEXT_PUBLIC_API_BASE_URL` and defaults to `http://localhost:8080`.

## Troubleshooting

- `OPENROUTER_API_KEY` missing: live chat requests fail, but local tests should still pass.
- SQLite errors: remove the local database file and restart the backend.
- CORS errors: confirm the backend is running on `BACKEND_PORT` and `FRONTEND_ORIGIN` matches the frontend dev URL.
- Frontend API errors: confirm `NEXT_PUBLIC_API_BASE_URL` points at the backend.
