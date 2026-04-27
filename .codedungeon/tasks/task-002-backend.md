# Task 002: Backend API

PROJECT_RULES_STATUS: approved
PROJECT_RULES_DIGEST: 866b530acc08b6f9cad19c70409f2f92da6a0fe0d56196adb9a0808ac57b322e
PROJECT_RULES_READ: yes

Owner: backend worker

Files:
- `backend/**`

Acceptance:
- Rust 2024 Axum API implements `/health`, conversations, messages, chat, and streaming chat.
- SQLite persistence initializes automatically.
- OpenRouter access is server-side and mockable in tests.
- Backend tests cover health, validation, persistence, chat, streaming, and provider failure.

