# GửiVề Lite — Purpose-Bound Envelope Payments

[![Contracts CI](https://github.com/vhl2873/tk2-web3/actions/workflows/contracts.yml/badge.svg)](https://github.com/vhl2873/tk2-web3/actions/workflows/contracts.yml)
[![Frontend CI](https://github.com/vhl2873/tk2-web3/actions/workflows/frontend.yml/badge.svg)](https://github.com/vhl2873/tk2-web3/actions/workflows/frontend.yml)

A purpose-bound remittance prototype on Soroban (Stellar smart contracts,
Rust): a sender splits a transfer into "envelopes" restricted to a merchant
category (school, pharmacy, clinic) plus unconditional free cash, and the
receiver can only spend an envelope at a merchant verified under that exact
category. This is Stellar hackathon Cấp độ 3 ("Advanced Smart Contracts +
Production-Ready dApp") and doubles as the on-chain prototype for the
[GửiVề](.) Cấp độ 4 proposal — see `CLAUDE.md` for the full product context
and the business invariants this contract enforces.

Made of 3 contracts that talk to each other through cross-contract calls:
`merchant_registry` (admin-curated merchant directory, timelocked
registration), `factory` (deploys one `allocation` instance per send),
`allocation` (escrow: fund/redeem/withdraw_free/sweep_expired/refund) — plus
a Next.js frontend that connects to Stellar wallets.

> **Status:** contracts are rewritten and fully tested (see below); the
> frontend (`web/`) and a fresh testnet deployment are still the crowdfunding
> version from the project this was bootstrapped from and have not been
> redone yet — see [Status & what's left](#status--whats-left).

## Architecture

```mermaid
flowchart TB
    subgraph Frontend["web/ — Next.js App Router (pending rewrite)"]
        Pages["Pages: sender / receiver / merchant views"]
        Hooks["useTxStatus + useContractEvents"]
        WalletLib["lib/wallet.ts"]
    end

    subgraph Wallets["Stellar wallets (StellarWalletsKit)"]
        Freighter
        xBull
        Lobstr
        Albedo
    end

    RPC["Soroban RPC\nsoroban-testnet.stellar.org"]

    subgraph Contracts["Soroban Contracts"]
        Registry["merchant_registry"]
        Factory["factory"]
        Allocation["allocation (many instances)"]
        Token["token SEP-41 / SAC"]
    end

    Pages --> Hooks
    Pages --> WalletLib
    Hooks --> RPC
    WalletLib --> Wallets
    Wallets -. sign transaction .-> RPC

    RPC --> Registry
    RPC --> Factory
    RPC --> Allocation

    Factory -- "1 deploy_v2(wasm_hash, salt)" --> Allocation
    Allocation -- "2 verify_merchant(addr, category)" --> Registry
    Allocation -- "3 transfer" --> Token
```

The cross-contract chain that matters is inside `allocation.redeem()`:
verify the merchant against `merchant_registry` under the envelope's
category, only then move funds — a business-driven call, not one added for
appearance. `factory` itself does **not** call `merchant_registry`: it holds
its own `allocation` wasm hash and just passes the registry's address
through to the new instance's constructor.

## Structure

```
contracts/
├── shared/             # shared types: Category, Envelope, MerchantInfo, AllocationInfo
├── merchant_registry/   # admin add/revoke merchant (timelocked), verify_merchant, listing
├── factory/             # deploys one allocation per send, keeps deploy history
└── allocation/           # fund/redeem/withdraw_free/sweep_expired/refund escrow
web/                      # Next.js App Router — frontend (still the old crowdfunding UI)
```

## Business invariants (see `CLAUDE.md` for the full list)

These are product/ethics constraints enforced in `contracts/allocation`, not
incidental implementation details:

1. An expired envelope's balance becomes the **receiver's** free cash —
   never returned to the sender (`sweep_expired`,
   `contracts/allocation/src/lib.rs:287-325`).
2. A sender can bind at most 70% of a send into envelopes; the rest is
   always the receiver's free cash (`fund`,
   `contracts/allocation/src/lib.rs:160-168`).
3. Only a merchant verified by `merchant_registry` under the envelope's
   *exact* category can receive money from it (`redeem`,
   `contracts/allocation/src/lib.rs:225-229`).
4. Sender can refund the untouched balance only within 24h of funding
   (`refund`, `contracts/allocation/src/lib.rs:337-340`).

## Status & what's left

- ✅ All 3 contracts rewritten for the envelope-payment domain, fully
  tested (52 tests, see below), CI-green.
- ⏳ **Not yet redeployed to testnet** — the addresses/tx hashes that used
  to live in this section belonged to the old crowdfunding contracts and
  have been removed rather than left stale or replaced with fabricated
  data.
- ⏳ **Frontend (`web/`) not yet rewritten** — it still implements the old
  crowdfunding UI (campaign list/detail/create-campaign) against the old
  `campaign`/`registry` contract interfaces. It will not run correctly
  against the new contracts until it's rewritten for
  `allocation`/`merchant_registry`/`factory`.
- ⏳ Screenshots, a live demo link, and a video demo depend on the two
  items above and are pending.

## Requirement checklist mapping

| Requirement | File : line | Notes |
| --- | --- | --- |
| Workspace with 3 contract crates + `shared` crate | `Cargo.toml:1-8` | `contracts/{merchant_registry,factory,allocation,shared}` |
| Release profile optimized for wasm | `Cargo.toml:19-26` | `opt-level="z"`, `lto=true`, `codegen-units=1`, `panic="abort"` |
| `merchant_registry.init(admin)` callable only once | `contracts/merchant_registry/src/lib.rs:45-52` | `has_admin` guard |
| Admin-only state-changing function | `contracts/merchant_registry/src/lib.rs:57-84` | `add_merchant`, timelocked |
| Cross-contract read entry point | `contracts/merchant_registry/src/lib.rs:107-115` | `verify_merchant`, no `require_auth` (read-only) |
| Pagination clamped to `MAX_PAGE_SIZE` | `contracts/merchant_registry/src/lib.rs:130-153` | `list_merchants` |
| Error enum with explicit codes | `contracts/merchant_registry/src/error.rs` | 4 variants |
| merchant_registry tests | `contracts/merchant_registry/src/test.rs` | 15 tests |
| `factory.deploy_allocation` uses `deployer()+salt` | `contracts/factory/src/lib.rs:64-99` | deterministic deploy, event on success |
| Factory tests use the real allocation wasm | `contracts/factory/src/test.rs` | 10 tests, incl. wasm-not-set + duplicate salt + real deploy |
| `redeem`/`withdraw_free`/`refund` call `token::Client` | `contracts/allocation/src/lib.rs:171-175,237-241,272-276,359-363` | |
| Structured event topics | `contracts/allocation/src/lib.rs:27-75` | `#[contractevent(topics=[...])]`, `RedeemEvent` topics `(receiver, merchant)` |
| Allocation tests, all invariant cases | `contracts/allocation/src/test.rs` | 27 tests |
| `contracts.yml` (fmt→clippy→test→build→artifact, cache) | `.github/workflows/contracts.yml` | |
| `frontend.yml` (lint→vitest→build) | `.github/workflows/frontend.yml` | |
| `deploy-testnet.yml` (workflow_dispatch, secret, job summary) | `.github/workflows/deploy-testnet.yml` | options: `merchant_registry`/`factory` |
| CI badges in README | `README.md:3-4` | |
| Mandatory mobile-first + product rules | `CLAUDE.md` | |
| `web/` Next.js App Router | `web/src/app/` | ⏳ still the old crowdfunding UI, not yet rewritten |
| Wallet kit with 4 wallets | `web/src/lib/wallet.ts` | unchanged, generic — no rewrite needed |
| `lib/errors.ts`: wallet/signing/balance error mapping | `web/src/lib/errors.ts` | ⏳ still keyed on `registry`/`factory`/`campaign`, needs `merchant_registry`/`factory`/`allocation` error tables |
| `useTxStatus`/`useContractEvents` hooks | `web/src/hooks/` | unchanged, generic — no rewrite needed |

## Build & test (contracts)

```bash
# Install the wasm target (one-time)
rustup target add wasm32v1-none

# Test the whole workspace (52 tests)
cargo test --workspace

# Format + lint, matching CI exactly
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings

# Build optimized wasm (uses stellar-cli, see .github/workflows/contracts.yml)
stellar contract build

# Or a plain cargo build (less optimized than `stellar contract build`)
cargo build --release --target wasm32v1-none --workspace
```

Manual testnet deploy: use `.github/workflows/deploy-testnet.yml`
(`workflow_dispatch`, requires the `STELLAR_SECRET_KEY` secret; choices are
`merchant_registry` or `factory` — `allocation` is always created
dynamically via `factory.deploy_allocation()`, so there's no standalone
"sample instance" to deploy by hand), or `stellar-cli` directly: deploy
`merchant_registry` → `init` → deploy `factory` → `init(admin,
merchant_registry_id)` → upload the `allocation` wasm → `set_allocation_wasm`.

## Frontend (`web/`)

⏳ Not yet rewritten for the new contracts — running it today would still
talk to the old `campaign`/`registry` interface. The commands below work
(it's a valid Next.js app), but the pages/lib files under `web/src/` need
to be rewritten against `allocation`/`merchant_registry`/`factory` before
this is usable for GửiVề Lite.

```bash
cd web
cp .env.example .env.local
npm install
npm run dev      # http://localhost:3000
npm run lint
npm run test      # vitest run
npm run build
```

Wallet connection via `@creit.tech/stellar-wallets-kit` (Freighter, xBull,
Lobstr, Albedo) — this part is generic and doesn't need to change. See
`CLAUDE.md` at the repo root for the mandatory mobile-first and product
rules the rewrite must follow.

## CI/CD

- `contracts.yml` — fmt → clippy (`-D warnings`) → test → `stellar contract
  build` → upload the `.wasm` artifact, runs on changes under `contracts/**`.
- `frontend.yml` — lint → `vitest run` → build, runs on changes under `web/**`.
- `deploy-testnet.yml` — manual (`workflow_dispatch`), deploys
  `merchant_registry` or `factory` to Stellar Testnet using the
  `STELLAR_SECRET_KEY` secret, prints the contract ID to the job summary.

## Design decisions & tradeoffs

- **Read the address from storage and `require_auth()` on it, instead of
  taking a "caller" argument** (all 3 contracts): prevents someone from
  passing a different address and signing under a false identity — safer
  than trusting an input argument. Tradeoff: the function signature doesn't
  make "who's allowed to call this" obvious; you have to read the code.
- **`allocation`'s state all lives in instance storage, no persistent
  entries** (`contracts/allocation/src/storage.rs`): envelope count is
  capped at `MAX_PAGE_SIZE` (50) by `fund()`, so unlike
  `merchant_registry`/`factory` (genuinely unbounded merchant/deploy lists,
  which need persistent storage + an index), everything here fits
  comfortably under the ~100KB instance storage cap. Tradeoff: this only
  holds because of that cap — raising it would need revisiting the storage
  design.
- **`#[contractclient]` instead of depending directly on the
  `merchant_registry` crate** when `allocation` needs to call it: a direct
  crate dependency would make both contracts export a symbol named `init`,
  causing a linker error when building to wasm (the same issue the original
  crowdfunding `factory → registry` link had). `#[contractclient]` only
  generates cross-contract call code, no exports, so it's safe — the
  tradeoff is re-declaring a minimal interface
  (`contracts/allocation/src/merchant_registry_client.rs`) instead of
  reusing the existing type.
- **`env.events().publish()` is deprecated in `soroban-sdk` 27.0.6** (a real
  compiler warning, not a guess) in favor of the `#[contractevent]` macro —
  every event in all 3 contracts uses the macro. `RedeemEvent` still carries
  the exact topic/data shape the product spec calls for — `(receiver,
  merchant)` topics, `(envelope_id, amount, remaining)` data — just
  expressed via `#[topic]` field attributes instead of a raw `publish()`
  call.
- **Merchant timelock (24h), refund window (24h), and the 70% envelope cap
  are placeholder constants pending product sign-off** — they're named
  constants (`MERCHANT_TIMELOCK_SECS`, `REFUND_WINDOW_SECS`,
  `MAX_BOUND_PERCENT`) specifically so they're one line to change once
  confirmed, not because the exact numbers are unimportant.
- **Envelope `id` is just its index into `get_envelopes()`'s return Vec**,
  not a separately allocated identifier: simpler storage, but it means the
  frontend must treat that Vec's order as stable (it is — envelopes are
  never reordered, only zeroed out in place).
- **`factory` does not cross-contract call `merchant_registry` at deploy
  time** — it only holds its own `allocation` wasm hash and passes the
  registry's address through to the new instance's constructor. Simpler
  than the old `factory → registry` wasm-hash lookup, and correctly moves
  the one cross-contract call that matters (`verify_merchant`) into
  `allocation.redeem()`, where the business logic actually needs it.

## Security notes

- **Admin authority is centralized in `merchant_registry`**: a single key
  controls `add_merchant`/`revoke_merchant`. If that key leaks, an attacker
  could register a malicious "merchant" address (subject to the 24h
  timelock, which gives a window to catch it) or revoke legitimate ones.
  Acceptable for the current prototype scope; a production system should
  consider a multisig or longer timelock on these functions.
- **Checks-effects-interactions in every money-moving function**:
  `redeem`/`withdraw_free`/`sweep_expired`/`refund` all update their balance
  in storage **before** calling `token::Client::transfer`
  (`contracts/allocation/src/lib.rs`), preventing a malicious token contract
  from re-entering mid-transfer.
- **`sweep_expired` is intentionally permissionless** (no `require_auth`,
  see `contracts/allocation/src/lib.rs:287-293`): it only ever moves already
  -expired envelope balance into the receiver's own free cash, so there's
  no value anyone else could extract by calling it — allowing anyone to
  trigger it (not just the receiver) means expired money doesn't sit stuck
  waiting for the receiver to remember to claim it.
- **`factory` doesn't restrict who can create an allocation**: any address
  can call `deploy_allocation` naming any sender/receiver pair (it only
  needs to sign as the `sender` it names) — a potential spam vector, but
  acceptable at prototype scope since every deploy costs the caller real
  network fees.
- **Duplicate salts are rejected automatically by the Soroban host**
  (deterministic deployment) — factory doesn't need to track used salts
  itself, which shrinks the bug surface.
- **No upgrade mechanism for any of the 3 contracts** — once deployed,
  their logic can't change except by deploying a new contract. Deliberate
  (simplicity, easier to audit), not an oversight, but worth knowing before
  going to production.
- **No independent third-party security audit.** The contracts have only
  been verified with unit tests (52 tests) — not sufficient for a mainnet
  deployment handling real value.

## Screenshots / Live demo / Video demo

Pending — see [Status & what's left](#status--whats-left). The previous
version of this README had real screenshots and a live Vercel link for the
crowdfunding UI; those are gone now because they describe a UI this repo no
longer runs, not because they were forgotten.
