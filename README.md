# Paymos Substreams — Ethereum Mainnet ERC-20 Transfers (`paymos_erc20_transfers`)

A production-grade [The Graph](https://thegraph.com/) / [StreamingFast Substreams](https://substreams.dev/) Rust/WASM package that indexes ERC-20 `Transfer(address,address,uint256)` events on Ethereum mainnet (`ERC20`, chain ID `1`) for all **5 canonical [Paymos](https://paymos.io/) assets**: **4 stablecoins (`USDT`, `USDC`, `USD1`, `DAI`) and gold-backed `XAUT`**.

## Canonical Ethereum Mainnet Token Catalog

Every contract address, decimal scale, and asset classification is pinned to the live [Paymos Supported Currencies](https://paymos.io/docs/supported-currencies) catalog:

| Symbol | Asset Class | On-Chain Decimals | Invoice Precision | Ethereum Mainnet Contract (`ERC20`) |
| --- | --- | --- | --- | --- |
| `USDT` | `stablecoin` | `6` | 2 decimals | `0xdac17f958d2ee523a2206206994597c13d831ec7` |
| `USDC` | `stablecoin` | `6` | 2 decimals | `0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48` |
| `USD1` | `stablecoin` | `18` | 2 decimals | `0x8d0d000ee44948fc98c9b98a4fa4921476f08b0d` |
| `DAI` | `stablecoin` | `18` | 2 decimals | `0x6b175474e89094c44da98b954eedeac495271d0f` |
| `XAUT` | `gold_backed` | `6` | 6 decimals | `0x68749665ff8d2d112fa859aa293f07a622782f38` |

> **Asset separation:** `XAUT` (Tether Gold) is a gold-backed asset (`asset_class = "gold_backed"`), distinct from the 4 USD stablecoins (`USDT`, `USDC`, `USD1`, `DAI`, `asset_class = "stablecoin"`).

## Modules & Protobuf Schema

Schema source: [`proto/paymos/v1/transfers.proto`](https://github.com/Paymos-labs/substreams-paymos/blob/main/proto/paymos/v1/transfers.proto).

### `map_paymos_transfers`
- **Input:** `sf.ethereum.type.v2.Block` (`initialBlock: 4634748`, Ethereum USDT deployment)
- **Output:** `proto:paymos.v1.PaymosTransferEvents`
- **Behavior:**
  - Processes successful Ethereum mainnet transactions (`TransactionTraceStatus::Succeeded`) with valid 32-byte transaction hashes and non-empty receipts.
  - Matches `Transfer(address,address,uint256)` logs (`topic0 = 0xddf252ad1be2c89b69c2b068fc378daa952ba7f163c4a11628f55a4df523b3ef`) strictly emitted by the 5 Paymos Ethereum mainnet contracts.
  - Validates 32-byte indexed address topics (including zero-padded upper 12 bytes) and exact 32-byte `uint256` data payloads without panicking on malformed logs or incomplete blocks.
  - Formats full 256-bit amounts in pure Rust (`amount_raw` and fixed-scale `amount_decimal`) with exact 6-decimal and 18-decimal precision, including values above `u128::MAX`.

### `map_filtered_paymos_transfers`
- **Inputs:** `params: string` + `map: map_paymos_transfers`
- **Output:** `proto:paymos.v1.PaymosTransferEvents`
- **Parameter syntax:** Raw, unencoded `key=value` pairs separated by `&` with comma-separated values (percent-encoding such as `%2C` is rejected rather than URL-decoded; empty `&` segments and empty `,` items fail closed). An empty or whitespace-only string passes all events through.
- **Supported keys:**
  - `symbol` — `USDT`, `USDC`, `USD1`, `DAI`, `XAUT` (case-insensitive)
  - `asset_class` — `stablecoin` or `gold_backed` (case-insensitive)
  - `from` — lowercase or checksummed 20-byte `0x` Ethereum sender address
  - `to` — lowercase or checksummed 20-byte `0x` Ethereum recipient address
  - `address` — matches either `from` or `to`

### Output Fields (`paymos.v1.PaymosTransferEvent`)

| Field | Type | Description |
| --- | --- | --- |
| `tx_hash` | `string` | Lowercase `0x`-prefixed 32-byte transaction hash |
| `log_index` | `uint32` | Block-scoped log index (`Log.block_index`) |
| `block_number` | `uint64` | Ethereum mainnet block number |
| `timestamp` | `uint64` | Block header timestamp in Unix seconds (UTC) |
| `token_symbol` | `string` | `USDT`, `USDC`, `USD1`, `DAI`, or `XAUT` |
| `asset_class` | `string` | `"stablecoin"` or `"gold_backed"` |
| `contract_address` | `string` | Lowercase `0x`-prefixed 20-byte contract address |
| `from` | `string` | Lowercase `0x`-prefixed 20-byte sender address |
| `to` | `string` | Lowercase `0x`-prefixed 20-byte recipient address |
| `amount_raw` | `string` | Exact base-10 unsigned 256-bit integer in smallest token units |
| `amount_decimal` | `string` | Exact fixed-precision base-10 decimal scaled by `decimals` |
| `decimals` | `uint32` | On-chain ERC-20 decimal places (`6` or `18`) |

## Usage

### Run from the Substreams Registry

```bash
substreams gui paymos-erc20-transfers@v1.0.0 map_paymos_transfers \
  -e mainnet.eth.streamingfast.io:443 \
  -s 22000000 -t +10
```

Filter for specific assets or merchant treasury addresses:

```bash
substreams run paymos-erc20-transfers@v1.0.0 map_filtered_paymos_transfers \
  -e mainnet.eth.streamingfast.io:443 \
  -p map_filtered_paymos_transfers="asset_class=stablecoin&symbol=USDT,USDC" \
  -s 22000000 -t +10
```

### Build & Pack from Source

Requires Rust (`1.85+`) with the `wasm32-unknown-unknown` target and the [Substreams CLI](https://docs.substreams.dev/):

```bash
rustup target add wasm32-unknown-unknown
cargo test --locked
cargo build --locked --target wasm32-unknown-unknown --release
substreams pack substreams.yaml
substreams info paymos-erc20-transfers-v1.0.0.spkg
substreams registry verify paymos-erc20-transfers-v1.0.0.spkg
```

## About Paymos

[Paymos](https://paymos.io/) is a custodial crypto payment processor for merchants accepting **4 stablecoins (`USDT`, `USDC`, `USD1`, `DAI`) and gold-backed `XAUT`** across **13 mainnet deposit networks** (**11 withdrawal networks**; `NEAR` and `SUI` are deposit-only) with invoice pricing across **45 ISO 4217 fiat currencies**, unified double-entry merchant balances per asset, no rolling reserves, self-serve onboarding with no KYC/KYB gating Sandbox or Production at sign-up, and transparent [pricing](https://paymos.io/pricing) (1.0% standard incoming processing fee, reduced down to 0.3% on request for high-volume merchants, and 0% Paymos withdrawal commission (disclosed subsidised network fees only)).

## Documentation & Links

- [Paymos Homepage](https://paymos.io/)
- [Paymos API Overview](https://paymos.io/docs/overview)
- [Supported Currencies & Networks](https://paymos.io/docs/supported-currencies)
- [Webhook Signature Verification](https://paymos.io/docs/webhooks/verify)
- [Pricing](https://paymos.io/pricing)
- [Changelog](https://github.com/Paymos-labs/substreams-paymos/blob/main/CHANGELOG.md)
- [Security Policy](https://github.com/Paymos-labs/substreams-paymos/blob/main/SECURITY.md)
- [MIT License](https://github.com/Paymos-labs/substreams-paymos/blob/main/LICENSE)
