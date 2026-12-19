// @generated
// Wire-compatible prost 0.13 bindings for proto/paymos/v1/transfers.proto.

/// Collection of ERC-20 Transfer events emitted by the 5 canonical Paymos
/// Ethereum mainnet token contracts within a single block.
#[allow(clippy::derive_partial_eq_without_eq)]
#[derive(Clone, PartialEq, ::prost::Message)]
pub struct PaymosTransferEvents {
    #[prost(message, repeated, tag = "1")]
    pub events: ::prost::alloc::vec::Vec<PaymosTransferEvent>,
}

/// A single decoded ERC-20 Transfer(address,address,uint256) event on Ethereum
/// mainnet for one of the 5 Paymos-supported ERC-20 assets.
#[allow(clippy::derive_partial_eq_without_eq)]
#[derive(Clone, PartialEq, ::prost::Message)]
pub struct PaymosTransferEvent {
    /// Lowercase 0x-prefixed 32-byte transaction hash.
    #[prost(string, tag = "1")]
    pub tx_hash: ::prost::alloc::string::String,
    /// Block-scoped log index (sf.ethereum.type.v2.Log.block_index).
    #[prost(uint32, tag = "2")]
    pub log_index: u32,
    /// Ethereum mainnet block number.
    #[prost(uint64, tag = "3")]
    pub block_number: u64,
    /// Block header timestamp in Unix seconds (UTC).
    #[prost(uint64, tag = "4")]
    pub timestamp: u64,
    /// Canonical Paymos currency symbol: USDT, USDC, USD1, DAI, or XAUT.
    #[prost(string, tag = "5")]
    pub token_symbol: ::prost::alloc::string::String,
    /// Asset classification: "stablecoin" (USDT, USDC, USD1, DAI) or "gold_backed" (XAUT).
    #[prost(string, tag = "6")]
    pub asset_class: ::prost::alloc::string::String,
    /// Lowercase 0x-prefixed 20-byte ERC-20 contract address.
    #[prost(string, tag = "7")]
    pub contract_address: ::prost::alloc::string::String,
    /// Lowercase 0x-prefixed 20-byte sender address decoded from topic1.
    #[prost(string, tag = "8")]
    pub from: ::prost::alloc::string::String,
    /// Lowercase 0x-prefixed 20-byte recipient address decoded from topic2.
    #[prost(string, tag = "9")]
    pub to: ::prost::alloc::string::String,
    /// Exact unsigned 256-bit base-10 integer amount in smallest on-chain token units.
    #[prost(string, tag = "10")]
    pub amount_raw: ::prost::alloc::string::String,
    /// Exact base-10 decimal amount scaled by `decimals` (fixed fractional precision).
    #[prost(string, tag = "11")]
    pub amount_decimal: ::prost::alloc::string::String,
    /// On-chain ERC-20 decimals (6 for USDT, USDC, XAUT; 18 for USD1, DAI).
    #[prost(uint32, tag = "12")]
    pub decimals: u32,
}
