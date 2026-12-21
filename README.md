# StockSense — Inventory & Replenishment Management Platform

StockSense is a full-stack, multi-store retail inventory & replenishment SaaS platform built with **Rust (Axum + Tokio + SQLx)**, **PostgreSQL**, **React + TypeScript + Vite + Tailwind CSS**, and **Docker Compose**.

## Architecture

```
├── backend/                     # Rust / Axum REST API
│   ├── migrations/              # SQLx PostgreSQL migrations (schema + replenishment)
│   ├── src/
│   │   ├── main.rs              # Server bootstrap, migrations, optional seed
│   │   ├── lib.rs               # AppState & library exports for testing
│   │   ├── config.rs            # Environment-driven configuration
│   │   ├── database/            # PostgreSQL pool & migration runner
│   │   ├── errors/              # Unified JSON error mapping (AppError)
│   │   ├── middleware/          # JWT + RBAC AuthUser extractor
│   │   ├── models/              # Request/response structs & DB row types
│   │   ├── services/            # Auth, inventory tx, PO workflow, replenishment, dashboard, AI
│   │   ├── handlers/            # Axum HTTP handlers
│   │   └── routes/              # Modular /api router & CORS/tracing layers
│   ├── tests/
│   │   ├── unit_and_auth_tests.rs
│   │   └── api_integration_tests.rs
│   └── Dockerfile
├── frontend/                    # React + TypeScript + Vite + Tailwind CSS
│   ├── src/
│   │   ├── components/          # Reusable UI & layout components
│   │   ├── context/             # AuthContext & ToastContext
│   │   ├── lib/                 # API client & format helpers
│   │   ├── pages/               # 12 SaaS pages
│   │   ├── types/               # Strict TypeScript API contracts
│   │   └── test/                # Vitest + React Testing Library tests
│   ├── nginx.conf
│   └── Dockerfile
├── docker-compose.yml           # PostgreSQL 16 + Backend + Frontend stack
└── .env.example
```

## Quick Start (Docker Compose)

1. Copy environment configuration:
   ```bash
   cp .env.example .env
   ```
2. Update `JWT_SECRET` (minimum 32 characters) and database passwords in `.env` for non-local environments.
3. Build and start the entire stack:
   ```bash
   docker compose up --build
   ```
4. Open the application:
   - **Frontend UI:** http://localhost:3000
   - **Backend API:** http://localhost:8080/api/health

Database migrations run automatically on backend startup via `sqlx::migrate!("./migrations")`.

When `SEED_DEMO_DATA=true` (default in `docker-compose.yml`) and the `users` table is empty, StockSense seeds real PostgreSQL records using Argon2id password hashing:
- **Admin:** `SEED_ADMIN_EMAIL` / `SEED_ADMIN_PASSWORD` (defaults in `.env.example`: `admin@stocksense.io` / `AdminPass123!`)
- **Store Manager:** `SEED_MANAGER_EMAIL` / `SEED_MANAGER_PASSWORD` (defaults in `.env.example`: `manager@stocksense.io` / `ManagerPass123!`)

## Key Features

- **Authentication & RBAC:** Argon2id hashing, HS256 JWT tokens, protected routes, live role/assignment lookup.
  - `ADMIN`: full access to users, products, stores, inventory, PO approvals, and all stores.
  - `STORE_MANAGER`: scoped to assigned stores across inventory, movements, PO creation, replenishment, dashboard, and AI assistant.
- **Transactional Inventory & PO Workflows:**
  - Stock updates lock rows (`SELECT ... FOR UPDATE`) and write `stock_movements` atomically.
  - Purchase order totals are computed server-side from `products.unit_price`.
  - Marking a purchase order `RECEIVED` atomically increments `stock_levels`, records `PO_RECEIPT` movements, and marks matching pending replenishment suggestions as `ORDERED`.
- **Replenishment Engine:**
  - Evaluates every product in every store; triggers when `current_stock < reorder_threshold`.
  - Computes `suggested_quantity = target_stock - current_stock`, preventing zero/negative quantities.
  - Partial unique index `uq_pending_replenishment` prevents duplicate `PENDING` suggestions.
- **Safe AI Inventory Assistant:**
  - Uses configurable OpenAI-compatible LLM endpoints (`AI_API_KEY`, `AI_API_URL`, `AI_MODEL`).
  - Falls back cleanly to a clearly labeled validated rule-based engine when no `AI_API_KEY` is configured.
  - Never executes arbitrary SQL, enforces RBAC store scoping, and never exposes secrets or password hashes.

## API Overview

| Group | Endpoints |
|-------|-----------|
| Health | `GET /api/health` |
| Auth | `POST /api/auth/register`, `POST /api/auth/login`, `POST /api/auth/logout`, `GET /api/auth/me` |
| Users (ADMIN) | `GET/POST /api/users`, `PUT /api/users/:id/role`, `PUT /api/users/:id/stores`, `DELETE /api/users/:id` |
| Products | `GET/POST /api/products`, `GET/PUT/DELETE /api/products/:id` |
| Stores | `GET/POST /api/stores`, `GET/PUT/DELETE /api/stores/:id` |
| Inventory | `GET /api/inventory`, `GET /api/inventory/store/:store_id`, `PUT /api/inventory/:id`, `POST /api/inventory/adjust`, `GET /api/inventory/low-stock`, `GET /api/inventory/movements` |
| Purchase Orders | `GET/POST /api/purchase-orders`, `GET /api/purchase-orders/:id`, `PUT /api/purchase-orders/:id/status` |
| Replenishment | `GET /api/replenishment/suggestions`, `POST /api/replenishment/generate`, `PUT /api/replenishment/suggestions/:id/dismiss`, `POST /api/replenishment/suggestions/:id/convert-to-po` |
| Dashboard | `GET /api/dashboard/summary` |
| AI Assistant | `GET /api/ai/status`, `POST /api/ai/chat` |

## Local Development (Without Docker)

### Backend
```bash
cd backend
cp ../.env.example .env
# Ensure PostgreSQL is running and DATABASE_URL matches
cargo run
```

### Frontend
```bash
cd frontend
npm install
npm run dev
```

Vite proxies `/api` requests to `http://localhost:8080`.

## Running Tests

### Backend Unit Tests
```bash
cd backend
cargo test --test unit_and_auth_tests
```

### Backend PostgreSQL Integration Tests
```bash
cd backend
DATABASE_URL=postgres://stocksense:password@localhost:5432/stocksense_test \
  cargo test --test api_integration_tests -- --ignored --test-threads=1
```

### Frontend Tests & Build
```bash
cd frontend
npm test
npm run build
```
