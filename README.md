# Exam Studio

Practice exams, spaced-repetition flashcards, and a freemium community library.
Rust (Axum + SQLx + Postgres) backend, Nuxt 4 SPA frontend. UI copy is Vietnamese.

## Prerequisites

- Docker (Postgres 17 runs in a container on host port 55432)
- Rust stable and `cargo`
- Node 20+ and `npm`
- Playwright's Chromium for the e2e tests: `cd frontend && npx playwright install chromium`

## Environment

Copy `.env.example` to `.env` at the repo root. The backend reads it on start.

| Variable | Purpose |
| --- | --- |
| `DATABASE_URL` | Postgres connection string (default points at the Docker DB on 55432) |
| `JWT_SECRET` | Signs the auth cookie; generate with `openssl rand -hex 32`. Placeholder or low-entropy values make the backend panic on start |
| `PORT` | Backend port (8080) |
| `FRONTEND_ORIGIN` | Allowed CORS origin (`http://localhost:3000`) |
| `COOKIE_SECURE` | `true` behind HTTPS, `false` locally |
| `ALLOW_SIMULATED_PAYMENTS` | `true` lets any logged-in user confirm their own order (demo checkout); default `false` |
| `PAYMENT_WEBHOOK_SECRET` | Optional; a gateway sending it in `x-payment-secret` can confirm orders even when simulated payments are off |
| `TRUST_PROXY` | `true` only behind a proxy that overwrites `x-forwarded-for`; otherwise login/register rate limits use the socket IP (default `false`) |

Do not `source .env` in the shell that runs the frontend or Playwright: its `PORT=8080` makes Nuxt bind the backend's port.
The backend commands below need `DATABASE_URL` exported for `sqlx` tests; the e2e and dev servers do not.

## Run it from a clean state

```sh
docker compose down -v && docker compose up -d db          # 1. fresh database
(cd backend && set -a && . ../.env && set +a \
  && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test)   # 2. backend gate
(cd backend && set -a && . ../.env && set +a && cargo run --bin seed)                # 3. seed sample content
cd frontend && npm install
npm run lint && npm run typecheck && npm run test && npm run build                    # 4. frontend gate
npm run test:e2e                                                                     # 5. e2e (starts both servers)
```

For day-to-day work: `cd backend && cargo run` and `cd frontend && npm run dev`, then open http://localhost:3000.

## Seed data

`cargo run --bin seed` is idempotent (a second run prints `already seeded`). It creates a system account
`seed@exam-studio.local` that nobody can sign in to (random, discarded password). It owns the public sample
content: the "Kiểm tra toàn bộ (76 câu)" freemium template, a sample flashcard deck and a freemium document.
Register your own account to use the app. To reset everything: `docker compose down -v`.

## Notes

- Payments are simulated. `POST /api/orders/{id}/confirm` marks an order paid with no gateway.
- Design rules live in `DESIGNSYSTEM.md` and `UIRULE.md`; the change spec is in `openspec/changes/build-exam-studio-v2/`.
