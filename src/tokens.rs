//! Canonical Paymos Ethereum mainnet (`ERC20`, chain ID `1`) asset catalog.
//!
//! Tracks all 5 Ethereum mainnet ERC-20 contracts supported by Paymos:
//! - 4 stablecoins: `USDT` (6dp), `USDC` (6dp), `USD1` (18dp), `DAI` (18dp)
//! - 1 gold-backed asset: `XAUT` (6dp)

/// Keccak-256 hash of `Transfer(address,address,uint256)`:
/// `0xddf252ad1be2c89b69c2b068fc378daa952ba7f163c4a11628f55a4df523b3ef`.
pub const TRANSFER_TOPIC0: [u8; 32] = [
    0xdd, 0xf2, 0x52, 0xad, 0x1b, 0xe2, 0xc8, 0x9b, 0x69, 0xc2, 0xb0, 0x68, 0xfc, 0x37, 0x8d, 0xaa,
    0x95, 0x2b, 0xa7, 0xf1, 0x63, 0xc4, 0xa1, 0x16, 0x28, 0xf5, 0x5a, 0x4d, 0xf5, 0x23, 0xb3, 0xef,
];

/// Asset classification separating Paymos stablecoins from gold-backed XAUT.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssetClass {
    /// USD-pegged stablecoins (`USDT`, `USDC`, `USD1`, `DAI`).
    Stablecoin,
    /// Gold-backed asset (`XAUT`, Tether Gold).
    GoldBacked,
}

impl AssetClass {
    /// Canonical Protobuf string value for `PaymosTransferEvent.asset_class`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Stablecoin => "stablecoin",
            Self::GoldBacked => "gold_backed",
        }
    }
}

/// Static metadata for a canonical Paymos Ethereum mainnet ERC-20 token contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaymosTokenSpec {
    /// Canonical Paymos currency symbol (`USDT`, `USDC`, `USD1`, `DAI`, or `XAUT`).
    pub symbol: &'static str,
    /// Asset class (`Stablecoin` or `GoldBacked`).
    pub asset_class: AssetClass,
    /// Raw 20-byte Ethereum mainnet contract address.
    pub address: [u8; 20],
    /// Lowercase `0x`-prefixed Ethereum mainnet contract address.
    pub address_hex: &'static str,
    /// On-chain ERC-20 decimal places.
    pub decimals: u32,
}

/// All 5 canonical Paymos Ethereum mainnet (`ERC20`) tokens.
pub const PAYMOS_ETHEREUM_TOKENS: [PaymosTokenSpec; 5] = [
    // Tether USD (USDT) — 6 decimals, stablecoin
    PaymosTokenSpec {
        symbol: "USDT",
        asset_class: AssetClass::Stablecoin,
        address: [
            0xda, 0xc1, 0x7f, 0x95, 0x8d, 0x2e, 0xe5, 0x23, 0xa2, 0x20, 0x62, 0x06, 0x99, 0x45,
            0x97, 0xc1, 0x3d, 0x83, 0x1e, 0xc7,
        ],
        address_hex: "0xdac17f958d2ee523a2206206994597c13d831ec7",
        decimals: 6,
    },
    // USD Coin (USDC) — 6 decimals, stablecoin
    PaymosTokenSpec {
        symbol: "USDC",
        asset_class: AssetClass::Stablecoin,
        address: [
            0xa0, 0xb8, 0x69, 0x91, 0xc6, 0x21, 0x8b, 0x36, 0xc1, 0xd1, 0x9d, 0x4a, 0x2e, 0x9e,
            0xb0, 0xce, 0x36, 0x06, 0xeb, 0x48,
        ],
        address_hex: "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48",
        decimals: 6,
    },
    // World Liberty Financial USD (USD1) — 18 decimals, stablecoin
    PaymosTokenSpec {
        symbol: "USD1",
        asset_class: AssetClass::Stablecoin,
        address: [
            0x8d, 0x0d, 0x00, 0x0e, 0xe4, 0x49, 0x48, 0xfc, 0x98, 0xc9, 0xb9, 0x8a, 0x4f, 0xa4,
            0x92, 0x14, 0x76, 0xf0, 0x8b, 0x0d,
        ],
        address_hex: "0x8d0d000ee44948fc98c9b98a4fa4921476f08b0d",
        decimals: 18,
    },
    // Dai Stablecoin (DAI) — 18 decimals, stablecoin
    PaymosTokenSpec {
        symbol: "DAI",
        asset_class: AssetClass::Stablecoin,
        address: [
            0x6b, 0x17, 0x54, 0x74, 0xe8, 0x90, 0x94, 0xc4, 0x4d, 0xa9, 0x8b, 0x95, 0x4e, 0xed,
            0xea, 0xc4, 0x95, 0x27, 0x1d, 0x0f,
        ],
        address_hex: "0x6b175474e89094c44da98b954eedeac495271d0f",
        decimals: 18,
    },
    // Tether Gold (XAUT) — 6 decimals, gold-backed asset
    PaymosTokenSpec {
        symbol: "XAUT",
        asset_class: AssetClass::GoldBacked,
        address: [
            0x68, 0x74, 0x96, 0x65, 0xff, 0x8d, 0x2d, 0x11, 0x2f, 0xa8, 0x59, 0xaa, 0x29, 0x3f,
            0x07, 0xa6, 0x22, 0x78, 0x2f, 0x38,
        ],
        address_hex: "0x68749665ff8d2d112fa859aa293f07a622782f38",
        decimals: 6,
    },
];

/// Resolves a raw Ethereum log address to a canonical Paymos Ethereum mainnet token.
///
/// Returns `None` for non-20-byte slices or contracts outside the 5-token Paymos catalog.
pub fn lookup_ethereum_token(address: &[u8]) -> Option<&'static PaymosTokenSpec> {
    let raw: [u8; 20] = address.try_into().ok()?;
    PAYMOS_ETHEREUM_TOKENS
        .iter()
        .find(|spec| spec.address == raw)
}
