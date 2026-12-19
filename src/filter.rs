//! Query-string parameter parsing and matching for `map_filtered_paymos_transfers`.
//!
//! Parameters use raw, unencoded `key=value` syntax separated by `&` with comma-separated
//! values within each key (percent-encoding such as `%2C` is rejected, not decoded):
//! - `symbol`: `USDT`, `USDC`, `USD1`, `DAI`, `XAUT` (case-insensitive)
//! - `asset_class`: `stablecoin`, `gold_backed` (case-insensitive)
//! - `from`: Ethereum 20-byte hex address (`0x...`, case-insensitive)
//! - `to`: Ethereum 20-byte hex address (`0x...`, case-insensitive)
//! - `address`: matches either `from` or `to` (`0x...`, case-insensitive)
//!
//! An empty or whitespace-only parameter string disables filtering and passes all decoded
//! Paymos transfers through. Empty `&` segments and empty `,` items are rejected.

use crate::pb::paymos::v1::PaymosTransferEvent;

/// Parsed transfer filter derived from Substreams module parameters.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct TransferFilter {
    pub symbols: Vec<String>,
    pub asset_classes: Vec<String>,
    pub from_addresses: Vec<String>,
    pub to_addresses: Vec<String>,
    pub any_addresses: Vec<String>,
}

impl TransferFilter {
    /// Parses a raw, unencoded query-string parameter value (e.g. `symbol=USDT,USDC&to=0x...`).
    ///
    /// Returns an error if an empty `&` segment, empty `,` value, unrecognized key, unknown
    /// symbol or asset class, or invalid Ethereum address is supplied.
    pub fn parse(params: &str) -> Result<Self, String> {
        let mut filter = Self::default();
        let trimmed = params.trim();
        if trimmed.is_empty() {
            return Ok(filter);
        }

        for segment in trimmed.split('&') {
            let pair = segment.trim();
            if pair.is_empty() {
                return Err(String::from(
                    "empty parameter segment (leading, trailing, or consecutive `&` is not allowed)",
                ));
            }
            let (raw_key, raw_val) = pair
                .split_once('=')
                .ok_or_else(|| format!("invalid parameter segment (expected key=value): {pair}"))?;

            let key = raw_key.trim().to_ascii_lowercase();
            if key.is_empty() {
                return Err(format!("missing parameter key in segment `{pair}`"));
            }

            let mut values = Vec::new();
            for item in raw_val.split(',') {
                let value = item.trim();
                if value.is_empty() {
                    return Err(format!(
                        "parameter `{key}` contains an empty value (trailing or consecutive `,` is not allowed)"
                    ));
                }
                values.push(value);
            }

            match key.as_str() {
                "symbol" => {
                    for value in values {
                        let sym = value.to_ascii_uppercase();
                        if !matches!(sym.as_str(), "USDT" | "USDC" | "USD1" | "DAI" | "XAUT") {
                            return Err(format!(
                                "unsupported Paymos Ethereum symbol `{value}` (expected USDT, USDC, USD1, DAI, or XAUT)"
                            ));
                        }
                        filter.symbols.push(sym);
                    }
                }
                "asset_class" => {
                    for value in values {
                        let cls = value.to_ascii_lowercase();
                        if !matches!(cls.as_str(), "stablecoin" | "gold_backed") {
                            return Err(format!(
                                "unsupported asset_class `{value}` (expected stablecoin or gold_backed)"
                            ));
                        }
                        filter.asset_classes.push(cls);
                    }
                }
                "from" => {
                    for value in values {
                        filter.from_addresses.push(normalize_evm_address(value)?);
                    }
                }
                "to" => {
                    for value in values {
                        filter.to_addresses.push(normalize_evm_address(value)?);
                    }
                }
                "address" => {
                    for value in values {
                        filter.any_addresses.push(normalize_evm_address(value)?);
                    }
                }
                _ => {
                    return Err(format!(
                        "unsupported filter parameter `{key}` (supported: symbol, asset_class, from, to, address)"
                    ));
                }
            }
        }

        Ok(filter)
    }

    /// Returns `true` if `event` satisfies all populated filter criteria.
    pub fn matches(&self, event: &PaymosTransferEvent) -> bool {
        if !self.symbols.is_empty() && !self.symbols.iter().any(|s| s == &event.token_symbol) {
            return false;
        }
        if !self.asset_classes.is_empty()
            && !self.asset_classes.iter().any(|c| c == &event.asset_class)
        {
            return false;
        }
        if !self.from_addresses.is_empty() && !self.from_addresses.iter().any(|a| a == &event.from)
        {
            return false;
        }
        if !self.to_addresses.is_empty() && !self.to_addresses.iter().any(|a| a == &event.to) {
            return false;
        }
        if !self.any_addresses.is_empty()
            && !self
                .any_addresses
                .iter()
                .any(|a| a == &event.from || a == &event.to)
        {
            return false;
        }
        true
    }
}

fn normalize_evm_address(raw: &str) -> Result<String, String> {
    let stripped = raw
        .strip_prefix("0x")
        .or_else(|| raw.strip_prefix("0X"))
        .unwrap_or(raw);

    if stripped.len() != 40 || !stripped.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!(
            "invalid Ethereum address `{raw}` (expected 20-byte hex address)"
        ));
    }

    Ok(format!("0x{}", stripped.to_ascii_lowercase()))
}
