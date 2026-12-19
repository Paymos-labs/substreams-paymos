# Changelog

All notable changes to `paymos_erc20_transfers` are documented in this file.

## [1.0.0] - 2026-12-19

### Added
- Initial StreamingFast / The Graph Substreams package (`paymos_erc20_transfers` `v1.0.0`) targeting Ethereum mainnet (`network: mainnet`, `initialBlock: 4634748`).
- `map_paymos_transfers` WASM map module decoding ERC-20 `Transfer(address,address,uint256)` events for all 5 canonical Paymos Ethereum mainnet (`ERC20`) assets:
  - 4 stablecoins (`asset_class = "stablecoin"`): `USDT` (`6` decimals), `USDC` (`6` decimals), `USD1` (`18` decimals), `DAI` (`18` decimals).
  - 1 gold-backed asset (`asset_class = "gold_backed"`): `XAUT` (`6` decimals).
- `map_filtered_paymos_transfers` parameterized map module supporting `symbol`, `asset_class`, `from`, `to`, and `address` query filters.
- Protobuf schema `proto/paymos/v1/transfers.proto` (`paymos.v1.PaymosTransferEvents` and `paymos.v1.PaymosTransferEvent`).
- Pure-Rust 256-bit unsigned integer base-10 and fixed-scale decimal formatter supporting full `uint256` precision (including values above `u128::MAX`) with zero panics on malformed or incomplete Ethereum block/log inputs.
- Unit test suite covering all 5 canonical contracts, exact 6-decimal and 18-decimal `uint256` scaling, asset class separation, malformed topic/data rejection, filter parsing, and Protobuf wire round-tripping.
