# Test Plan: gpt-copy-v2

PROJECT_RULES_STATUS: approved
PROJECT_RULES_DIGEST: 866b530acc08b6f9cad19c70409f2f92da6a0fe0d56196adb9a0808ac57b322e
PROJECT_RULES_READ: yes

## Backend Tests

- Health route returns `200` and JSON status.
- Empty or invalid chat request returns structured validation error.
- Creating a conversation stores and returns a stable ID and timestamp.
- Sending chat with a fake provider persists user and assistant messages.
- Streaming chat emits `token` and `done` events and persists final assistant text.
- Provider failure returns a structured error without persisting a fake assistant success.

## Frontend Tests

- Empty state renders before a conversation is selected.
- Composer disables submit while empty or while streaming.
- Sending a prompt appends user text and assistant draft.
- API validation handles malformed backend responses as UI errors.
- Health/status indicator supports loading, healthy, and error states when added in later oneshot.

## Smoke Test

- Playwright route-mocks backend endpoints.
- User enters a prompt and sees the assistant response rendered in the transcript.

## Failure Modes To Watch

- Secrets accidentally committed in `.env`, fixtures, docs, or test snapshots.
- Browser-side code importing provider credentials.
- Streaming parser losing final token or failing to clear loading state.
- SQLite schema not initialized before first request.
- Next build failing on server/client boundary mistakes.
