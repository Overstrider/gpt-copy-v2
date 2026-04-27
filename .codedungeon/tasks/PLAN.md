# Implementation Plan: gpt-copy-v2

PROJECT_RULES_STATUS: approved
PROJECT_RULES_DIGEST: 866b530acc08b6f9cad19c70409f2f92da6a0fe0d56196adb9a0808ac57b322e
PROJECT_RULES_READ: yes

## Task 1: Root Contract

Owner: orchestrator

- Create root `.gitignore`, `.env.example`, and `README.md`.
- Document all local commands and the no-secrets environment contract.
- Keep OpenRouter values as placeholders only.

## Task 2: Backend API

Owner: backend worker

- Create `backend/` Rust 2024 crate.
- Add Axum server, state wiring, CORS, tracing, dotenv loading.
- Add SQLite schema initialization and repository helpers.
- Add `/health`, conversation, message, `/api/chat`, and `/api/chat/stream` routes.
- Add OpenRouter client abstraction with fake provider support for tests.
- Add focused backend tests.

## Task 3: Frontend App

Owner: frontend worker

- Create `frontend/` Next.js App Router project.
- Add Tailwind, TypeScript, Vitest, Playwright, React Query, zod, lucide-react, markdown rendering.
- Build chat shell, conversation sidebar, transcript, composer, loading/error states, responsive mobile behavior.
- Add API client and streaming parser.
- Add focused component tests and Playwright smoke test.

## Task 4: Integration And Verification

Owner: orchestrator

- Run backend formatting/build/tests.
- Run frontend lint/typecheck/tests/build.
- Record concrete command results with `codedungeon qa record --phase 6`.
- Run adversarial review through `codedungeon review run` after persona findings exist.
- Render final report with `codedungeon report render`.

## Execution Order

1. Root Contract.
2. Backend API and Frontend App in parallel if file ownership stays separate.
3. Integration And Verification.
4. Review and final report.
