# Qolaq — Decentralized Mutual Aid (Soroban)

Qolaq is a minimal hackathon-ready prototype of a **mutual aid pool** on Stellar/Soroban:

- Members contribute funds into a shared pool.
- Members can submit claims.
- Claims are **automatically paid immediately** if simple, transparent rules are met (membership + minimum contribution + cooldown + max % of pool).

This repo contains:

- `contracts/qolaq-pool`: Soroban smart contract (Rust)
- `web`: a tiny React UI to connect a wallet, contribute, and claim

## Prereqs

- Rust (your toolchain is fine)
- Node.js 18+ (recommended 20+)
- `soroban` CLI
- A Soroban network to deploy to (local quickstart or testnet)

## Build & test (contract)

```powershell
cd contracts
cargo test
```

## Run (web)

```powershell
cd web
npm install
npm run dev
```

## Deploy (local quickstart)

If you don’t already have a local Soroban environment, the easiest path is the Stellar quickstart docker image.

1) Start quickstart (in a separate terminal):

```powershell
docker run --rm -it -p 8000:8000 stellar/quickstart:latest --standalone --enable-soroban-rpc
```

2) Configure soroban CLI network (example):

```powershell
soroban network add local --rpc-url http://localhost:8000/soroban/rpc --network-passphrase "Standalone Network ; February 2017"
```

3) Build contract WASM:

```powershell
cd contracts
cargo build --target wasm32-unknown-unknown --release -p qolaq-pool
```

4) Deploy the contract WASM:

```powershell
# Example placeholders; adjust if your CLI flags differ by version
soroban contract deploy --network local --wasm contracts\target\wasm32-unknown-unknown\release\qolaq_pool.wasm
```

5) Initialize the contract:

You’ll need:
- `ADMIN` = your address
- `TOKEN` = an SEP-41 token contract address you want to pool (local token contract)

Then call `init` with your chosen policy parameters.

## Contract API (high level)

- `init(admin, token, min_contribution_to_claim, max_claim_bps, claim_cooldown_ledgers)`
- `join(member)`
- `contribute(from, amount)`
- `claim(to, amount, memo)`
- `get_config()` / `get_member(addr)` / `get_pool_balance()`

## Notes / caveats

This is a prototype with simple automatic rules (no identity/oracles). For a real system you’d likely add:
- stronger eligibility logic (proofs/oracles)
- slashing / fraud controls
- multiple pools + risk parameters
- audits
