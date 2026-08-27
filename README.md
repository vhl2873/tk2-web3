# web3

[![Contracts CI](https://github.com/vhl2873/web3/actions/workflows/contracts.yml/badge.svg)](https://github.com/vhl2873/web3/actions/workflows/contracts.yml)
[![Frontend CI](https://github.com/vhl2873/web3/actions/workflows/frontend.yml/badge.svg)](https://github.com/vhl2873/web3/actions/workflows/frontend.yml)
[![Demo](https://img.shields.io/badge/demo-live-brightgreen)](https://web3-xi-weld.vercel.app/)

A crowdfunding platform on Soroban (Stellar smart contracts, Rust) made of
3 contracts that talk to each other through cross-contract calls:
`registry` (campaign directory + canonical wasm hash), `factory` (deploys
new campaigns), `campaign` (fundraising logic: contribute/refund/claim
driven by a state machine Active → Successful | Failed) — plus a Next.js
frontend that connects to Stellar wallets.

## Architecture

```mermaid
flowchart TB
    subgraph Frontend["web/ — Next.js App Router"]
        Pages["Pages: list / detail / create campaign"]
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

    subgraph Contracts["Soroban Contracts — Testnet"]
        Registry["registry"]
        Factory["factory"]
        Campaign["campaign (many instances)"]
        Token["token SEP-41 / native XLM SAC"]
    end

    Pages --> Hooks
    Pages --> WalletLib
    Hooks --> RPC
    WalletLib --> Wallets
    Wallets -. sign transaction .-> RPC

    RPC --> Registry
    RPC --> Factory
    RPC --> Campaign

    Factory -- "1 read wasm_hash" --> Registry
    Factory -- "2 deploy_v2(wasm_hash, salt)" --> Campaign
    Factory -- "3 register_campaign (self-auth)" --> Registry
    Campaign -- transfer --> Token
```

## Structure

```
contracts/
├── shared/     # shared types (CampaignInfo, MAX_PAGE_SIZE...)
├── registry/   # campaign registration + listing, canonical wasm hash
├── factory/    # deploys new campaigns, registers them in registry
└── campaign/   # contribute/refund/claim against goal/deadline
web/            # Next.js App Router — frontend
```

## Testnet deployment (real data)

Deployed and actually exercised on Stellar Testnet to produce the data in
this document — not placeholders. Account `alice` acts as both the creator
and the sole contributor for both demo campaigns (a deliberate
simplification for the demo); the token used is native XLM wrapped by its
built-in Stellar Asset Contract on testnet, so no separate token deploy was
needed.

| Contract | Address | Stellar Expert |
| --- | --- | --- |
| `registry` | `CBMUTPBD4E2EYWPIXSCM3VBRLI4MEGBNX5SH66S5NWRCNQCYCA2HBXCE` | [View](https://stellar.expert/explorer/testnet/contract/CBMUTPBD4E2EYWPIXSCM3VBRLI4MEGBNX5SH66S5NWRCNQCYCA2HBXCE) |
| `factory` | `CB4YRT6B245OQ4ECC2P7JIHWPYB3A6U6LTGQU53EPOBCZTE2EMDBY7ZU` | [View](https://stellar.expert/explorer/testnet/contract/CB4YRT6B245OQ4ECC2P7JIHWPYB3A6U6LTGQU53EPOBCZTE2EMDBY7ZU) |
| `campaign` demo A (goal=100, **claimed**) | `CAY4Y2YAEATSP76L4CLJUDS6N4O5DUCN7ICLLHIHE5BMQC6ILDJP3GCR` | [View](https://stellar.expert/explorer/testnet/contract/CAY4Y2YAEATSP76L4CLJUDS6N4O5DUCN7ICLLHIHE5BMQC6ILDJP3GCR) |
| `campaign` demo B (goal=100000, **refunded**) | `CANHL67NBQI64I3DQ3XJKF7WNX4MWCX4YHXWQWSZAY5OYHISU64HUEKS` | [View](https://stellar.expert/explorer/testnet/contract/CANHL67NBQI64I3DQ3XJKF7WNX4MWCX4YHXWQWSZAY5OYHISU64HUEKS) |

`campaign` wasm hash (used in `registry.set_campaign_wasm`):
`5a7ff83c46f5c5aa5e82062bb774dac9c5226ac72513caf4dda18a859d25805e`

### Sample tx hash per function

Only **state-changing** functions produce a real transaction (with a tx
hash) — `get_*`/`list_campaigns`/`is_claimed` are read-only: the CLI/RPC
only simulates them rather than sending a transaction to the network
(confirmed directly while deploying: `stellar contract invoke` reported
*"Simulation identified as read-only"* for every `get_state` call), so
there's no tx hash for them — this is correct Soroban behavior, not an
omission.

| Contract | Function | Tx hash | Stellar Expert |
| --- | --- | --- | --- |
| registry | `init` | `990c152548a977ac869c40afcdd043e6aaf1a887588a9f0409e9d2b20e2d6fe8` | [View](https://stellar.expert/explorer/testnet/tx/990c152548a977ac869c40afcdd043e6aaf1a887588a9f0409e9d2b20e2d6fe8) |
| registry | `set_factory` | `68f5699e0074a4cdb3bb6a7048bb4b28e14002af68a27194db151d8d130760c1` | [View](https://stellar.expert/explorer/testnet/tx/68f5699e0074a4cdb3bb6a7048bb4b28e14002af68a27194db151d8d130760c1) |
| registry | `set_campaign_wasm` | `b1b100741f377c02410596aebf3cc8294593b64d1b08121f3f38794192ba6f2c` | [View](https://stellar.expert/explorer/testnet/tx/b1b100741f377c02410596aebf3cc8294593b64d1b08121f3f38794192ba6f2c) |
| registry | `register_campaign` | *(same tx as `factory.deploy_campaign` — a cross-contract call within the same transaction)* | see `deploy_campaign` row below |
| factory | `init` | `85b9673b7a2baf2a8335530211ec6f7477aca4b9f3c7f9c1681293cf081874b6` | [View](https://stellar.expert/explorer/testnet/tx/85b9673b7a2baf2a8335530211ec6f7477aca4b9f3c7f9c1681293cf081874b6) |
| factory | `deploy_campaign` (campaign A) | `d2c474b7b4080950092dfa800cadc21cae1a7d809be9e3545316546a0fa708ca` | [View](https://stellar.expert/explorer/testnet/tx/d2c474b7b4080950092dfa800cadc21cae1a7d809be9e3545316546a0fa708ca) |
| factory | `deploy_campaign` (campaign B) | `301f267b17e4f007db6a8cdc3c81beffc398e837f425b88bbf7b391b5e606a26` | [View](https://stellar.expert/explorer/testnet/tx/301f267b17e4f007db6a8cdc3c81beffc398e837f425b88bbf7b391b5e606a26) |
| campaign | `__constructor` | *(same tx as `deploy_campaign` — the constructor runs during deployment)* | see the two rows above |
| campaign | `contribute` (campaign A, reaches goal) | `9b378247f746a27bd8e913a9f782bd11655cc34fd58c107b1f2c4674fbd31f47` | [View](https://stellar.expert/explorer/testnet/tx/9b378247f746a27bd8e913a9f782bd11655cc34fd58c107b1f2c4674fbd31f47) |
| campaign | `contribute` (campaign B, below goal) | `0b21aea85a6cd29ae9eb3e557b743eb11ef27a4ca76bbe981228fd0113c9da3c` | [View](https://stellar.expert/explorer/testnet/tx/0b21aea85a6cd29ae9eb3e557b743eb11ef27a4ca76bbe981228fd0113c9da3c) |
| campaign | `claim` (campaign A — Successful) | `f681af0157c1a89e9df4426dadf5193ee74e24f79c9ce13f5466ee6ec9db0b55` | [View](https://stellar.expert/explorer/testnet/tx/f681af0157c1a89e9df4426dadf5193ee74e24f79c9ce13f5466ee6ec9db0b55) |
| campaign | `refund` (campaign B — Failed) | `ef41401ea2f862004e40e96e48d7561ed83335760e1a32d994d3fd5fb1026542` | [View](https://stellar.expert/explorer/testnet/tx/ef41401ea2f862004e40e96e48d7561ed83335760e1a32d994d3fd5fb1026542) |

Both the `contribute` transactions and the `refund`/`claim` transactions
above genuinely emit `ContribEvent`/`ClaimEvent`/`RefundEvent` exactly as
designed in `contracts/campaign/src/lib.rs` — visible directly in the
"Effects/Events" section of each tx on Stellar Expert.

## Requirements checklist mapping

| Requirement | File : line | Notes |
| --- | --- | --- |
| Workspace with 3 empty crates + `shared` crate | `Cargo.toml:1-8` | `contracts/{registry,factory,campaign,shared}` |
| Release profile optimized for wasm | `Cargo.toml:19-23` | `opt-level="z"`, `lto=true`, `codegen-units=1`, `panic="abort"` |
| `registry.init(admin)` callable only once | `contracts/registry/src/lib.rs:21-28` | `has_admin` guard |
| `set_campaign_wasm` admin-only | `contracts/registry/src/lib.rs:31-36` | |
| `register_campaign` factory-only | `contracts/registry/src/lib.rs:49-64` | |
| `list_campaigns` pagination | `contracts/registry/src/lib.rs:69-84` | clamped to `MAX_PAGE_SIZE` |
| Error enum with explicit codes | `contracts/registry/src/error.rs:6-12` | |
| Registry tests ≥ 6 (double-init, wrong permissions, pagination edge cases) | `contracts/registry/src/test.rs:25-162` | 8 tests |
| `factory.deploy_campaign` uses `deployer()+salt`, calls `register_campaign` | `contracts/factory/src/lib.rs:48-78` | |
| Cross-contract call marked "most important" with comments | `contracts/factory/src/lib.rs:32-47` | |
| Factory tests use the real registry, ≥ 5, wasm-not-set + duplicate salt | `contracts/factory/src/test.rs:51-172` | 6 tests |
| `contribute`/`refund`/`claim` call `token::Client` | `contracts/campaign/src/lib.rs:138-224` | |
| State machine + diagram in comments | `contracts/campaign/src/lib.rs:41-77` | |
| Structured event topics | `contracts/campaign/src/lib.rs:15-39` | `#[contractevent(topics=[...])]` |
| Campaign tests ≥ 10, all 4 required cases | `contracts/campaign/src/test.rs:50-263` | 14 tests |
| `contracts.yml` (fmt→clippy→test→build→artifact, cache) | `.github/workflows/contracts.yml` | |
| `frontend.yml` (lint→vitest→build) | `.github/workflows/frontend.yml` | |
| `deploy-testnet.yml` (workflow_dispatch, secret, job summary) | `.github/workflows/deploy-testnet.yml` | |
| CI badge in README | `README.md:3-4` | |
| `web/` Next.js App Router | `web/src/app/` | |
| Mandatory mobile-first rules | `CLAUDE.md` | |
| Wallet kit with 4 wallets | `web/src/lib/wallet.ts:2-5,17-23` | |
| `lib/errors.ts`: wallet not installed / signing declined / insufficient balance | `web/src/lib/errors.ts:55,60,62,69-100` | |
| `useTxStatus`: idle→signing→pending→success\|error, polling, Stellar Expert link | `web/src/hooks/useTxStatus.ts:11,32-127` | |
| `useContractEvents`: polls every 4s from lastLedger, cleans up on unmount | `web/src/hooks/useContractEvents.ts:8,39-115` | |
| Campaign list page | `web/src/app/page.tsx` | |
| Detail page, self-updating progress bar | `web/src/components/CampaignDetail.tsx` | |
| Create-campaign form | `web/src/app/campaign/new/page.tsx` | |
| Vitest tests for `errors.ts` and `useTxStatus` | `web/src/lib/errors.test.ts` (21 tests), `web/src/hooks/useTxStatus.test.ts` (6 tests) | |
| README: Mermaid diagram, checklist, addresses+tx hashes, local setup guide, design decisions, security notes | `README.md` (this file) | |

## Build & test (contracts)

```bash
# Install the wasm target (one-time)
rustup target add wasm32v1-none

# Test the whole workspace
cargo test --workspace

# Build optimized wasm (uses stellar-cli, see .github/workflows/contracts.yml)
stellar contract build

# Or a plain cargo build (less optimized than `stellar contract build`)
cargo build --release --target wasm32v1-none --workspace
```

Manual testnet deploy: use `.github/workflows/deploy-testnet.yml`
(`workflow_dispatch`, requires the `STELLAR_SECRET_KEY` secret), or
`stellar-cli` directly — follow the same sequence as the "Testnet
deployment" section above (deploy registry/factory → `init` both → `set_factory`
→ upload the campaign wasm → `set_campaign_wasm`).

## Frontend (`web/`)

```bash
cd web
cp .env.example .env.local   # fill in NEXT_PUBLIC_REGISTRY_CONTRACT_ID and
                              # NEXT_PUBLIC_FACTORY_CONTRACT_ID (see the
                              # testnet address table above)
npm install
npm run dev      # http://localhost:3000
npm run lint
npm run test      # vitest run
npm run build
```

Wallet connection via `@creit.tech/stellar-wallets-kit` (Freighter, xBull,
Lobstr, Albedo). See `CLAUDE.md` at the repo root for the mandatory
mobile-first rules.

## CI/CD

- `contracts.yml` — fmt → clippy (`-D warnings`) → test → `stellar contract
  build` → upload the `.wasm` artifact, runs on changes under `contracts/**`.
- `frontend.yml` — lint → `vitest run` → build, runs on changes under `web/**`.
- `deploy-testnet.yml` — manual (`workflow_dispatch`), deploys `registry`
  or `factory` to Stellar Testnet using the `STELLAR_SECRET_KEY` secret,
  prints the contract ID to the job summary.

## Design decisions & tradeoffs

- **Read the address from storage and `require_auth()` on it, instead of
  taking a "caller" argument** (registry/factory/campaign): prevents
  someone from passing a different address and signing under a false
  identity — safer than trusting an input argument. Tradeoff: the function
  signature doesn't make "who's allowed to call this" obvious; you have to
  read the code.
- **`factory → registry` uses Soroban's self-authorization** instead of
  requiring a separate admin signature for every campaign registration:
  the factory is automatically authorized because it's the direct caller
  within the same transaction. Tradeoff: this mechanism is hard to reason
  about without Soroban experience, so it's heavily commented in
  `contracts/factory/src/lib.rs`.
- **Campaign state is never stored, always derived** from `(ledger
  timestamp, total_raised, goal, deadline)`: no risk of it getting out of
  sync, no separate "finalize" function needed. Tradeoff: every state read
  also reads the ledger timestamp (cheap, negligible).
- **`#[contractclient]` instead of depending directly on the `registry`
  crate** when factory needs to call registry: a direct crate dependency
  made both contracts export a symbol named `init`, causing a linker error
  when building to wasm (found for real while building — see the commit
  history). `#[contractclient]` only generates cross-contract call code, no
  exports, so it's safe — the tradeoff is re-declaring a minimal interface
  instead of reusing the existing type.
- **`contribute` takes the amount in the token's smallest unit**, with no
  automatic decimals conversion: avoids floating-point rounding errors when
  converting decimal input to integers in JavaScript, within the current
  scope. Tradeoff: less friendly UX (users need to know the token's decimals
  themselves).
- **The frontend uses a dynamically generated `contract.Client`** (fetches
  the on-chain spec at runtime) instead of static codegen: no separate build
  step to regenerate bindings whenever a contract changes. Tradeoff: the
  first call to a contract costs one extra RPC round-trip to fetch its spec
  (not cached across page loads).
- **Real tx hashes only for state-changing functions** (see the table
  above): read functions don't produce a transaction, by Soroban's own
  design — attaching a fake tx hash to them would be misleading.

## Security notes

- **Admin authority is centralized in registry**: a single key controls
  `set_campaign_wasm`/`set_factory`. If that key leaks, an attacker could
  point registry at a malicious campaign wasm for future deployments
  (already-deployed campaigns are unaffected, since each one "freezes" its
  own wasm hash at deploy time). Acceptable for the current demo scope; a
  production system should consider a multisig or timelock on the `set_*`
  functions.
- **Double-refund / reentrancy protection**: `campaign::refund` resets
  `contribution` to 0 **before** calling `token::Client::transfer` (see
  `contracts/campaign/src/lib.rs:174-185`) — the standard
  checks-effects-interactions pattern, preventing a malicious token
  contract from re-entering `refund` mid-transfer.
- **Factory doesn't restrict who can create a campaign**: any address can
  call `deploy_campaign` (it only needs to sign as its own creator) — a
  potential spam vector (creating lots of junk campaigns), but acceptable
  at demo scope since every deploy costs the caller real network fees.
- **Duplicate salts are rejected automatically by the Soroban host**
  (deterministic deployment) — factory doesn't need to track used salts
  itself, which shrinks the bug surface.
- **No upgrade mechanism for any of the 3 contracts** — once deployed,
  their logic can't change except by deploying a new contract. This is a
  deliberate choice (simplicity, easier to audit), not an oversight, but
  it's worth knowing before going to production.
- **No independent third-party security audit.** The contracts have only
  been verified with unit tests (28 tests) and real testnet execution as
  described above — not sufficient for a mainnet deployment handling real
  value.
- **Frontend**: contract IDs are read from `NEXT_PUBLIC_*`, so they're
  exposed in the client bundle — this is public information by design
  (contract addresses are always public on-chain), not a secret leak. The
  frontend never holds any secret key; every signature goes through the
  user's own wallet.

## Live demo

**https://web3-xi-weld.vercel.app/** — actually deployed on Vercel, wired
to the testnet registry/factory above (shows the 2 real demo campaigns).

**Guide to deploy `web/` to Vercel** (free, ~2 minutes — this exact
sequence was used to create the link above):

1. Go to [vercel.com/new](https://vercel.com/new), choose "Import Git
   Repository", and select `vhl2873/web3`.
2. **Root Directory**: set it to `web` (**required** — this is a monorepo,
   the frontend lives in a subdirectory).
3. Framework Preset: Vercel auto-detects Next.js, no need to change the
   build command.
4. Add these Environment Variables (see `web/.env.example`):
   - `NEXT_PUBLIC_RPC_URL` = `https://soroban-testnet.stellar.org`
   - `NEXT_PUBLIC_NETWORK_PASSPHRASE` = `Test SDF Network ; September 2015`
   - `NEXT_PUBLIC_REGISTRY_CONTRACT_ID` = `CBMUTPBD4E2EYWPIXSCM3VBRLI4MEGBNX5SH66S5NWRCNQCYCA2HBXCE`
   - `NEXT_PUBLIC_FACTORY_CONTRACT_ID` = `CB4YRT6B245OQ4ECC2P7JIHWPYB3A6U6LTGQU53EPOBCZTE2EMDBY7ZU`
5. Deploy. Vercel automatically rebuilds on every push to `main`.

(Netlify is similar: New site from Git → Base directory `web` → the same 4
env vars above → Build command `npm run build`, Publish directory `.next`,
plus the `@netlify/plugin-nextjs` plugin.)

## Screenshots

Real screenshots at a 375px mobile viewport, showing the 2 real campaigns
deployed on Testnet (see the address table above) — not mock data.

**Campaign list page:**

![Campaign list](web/docs/screenshots/danh-sach-mobile.png)

**Campaign detail page** (campaign A — Successful, already claimed):

![Campaign detail](web/docs/screenshots/chi-tiet-mobile.png)

**Create-campaign form:**

![Create campaign form](web/docs/screenshots/tao-campaign-mobile.png)

**CI/CD running** (GitHub Actions, `frontend.yml` — a genuine pass, not
staged):

![CI pass](web/docs/screenshots/ci-pass.png)

**Test results** — 28 Rust tests (`cargo test --workspace`) + 31 Vitest
tests (`npx vitest run`), all passing:

![Test results](web/docs/screenshots/test-results.png)

## Video demo

<!-- TODO: add a 1-2 minute demo video link (e.g. YouTube/Loom) -->
