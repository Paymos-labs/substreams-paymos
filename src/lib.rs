//! Paymos Ethereum mainnet ERC-20 `Transfer` Substreams module.
//!
//! Indexes `Transfer(address,address,uint256)` logs across the 5 canonical Paymos
//! Ethereum mainnet (`ERC20`) assets:
//! - 4 stablecoins: `USDT` (6dp), `USDC` (6dp), `USD1` (18dp), `DAI` (18dp)
//! - 1 gold-backed asset: `XAUT` (6dp)

#[forbid(unsafe_code)]
pub mod decimal;
#[forbid(unsafe_code)]
pub mod filter;
pub mod pb;
#[forbid(unsafe_code)]
pub mod tokens;

use pb::paymos::v1::{PaymosTransferEvent, PaymosTransferEvents};
use substreams::errors::Error;
use substreams_ethereum::pb::eth::v2::{Block, Log, TransactionTraceStatus};

use crate::decimal::format_u256_amount;
use crate::filter::TransferFilter;
use crate::tokens::{lookup_ethereum_token, TRANSFER_TOPIC0};

#[allow(clippy::not_unsafe_ptr_arg_deref)]
mod handlers {
    use super::*;

    /// Substreams map module emitting all Paymos-tracked ERC-20 `Transfer` events in a block.
    #[substreams::handlers::map]
    fn map_paymos_transfers(block: Block) -> Result<PaymosTransferEvents, Error> {
        Ok(extract_paymos_transfers(&block))
    }

    /// Substreams map module filtering `map_paymos_transfers` by raw unencoded query-string
    /// parameters (`symbol`, `asset_class`, `from`, `to`, `address`).
    #[substreams::handlers::map]
    fn map_filtered_paymos_transfers(
        params: String,
        transfers: PaymosTransferEvents,
    ) -> Result<PaymosTransferEvents, Error> {
        let filter = TransferFilter::parse(&params).map_err(Error::msg)?;
        let events = transfers
            .events
            .into_iter()
            .filter(|event| filter.matches(event))
            .collect();
        Ok(PaymosTransferEvents { events })
    }
}

pub use handlers::*;

/// Extracts all valid Paymos ERC-20 `Transfer` events from successful transactions in `block`.
///
/// Never panics on malformed or incomplete blocks, missing headers/receipts, non-32-byte
/// transaction hashes, short or dirty ABI topics, or malformed log data.
pub fn extract_paymos_transfers(block: &Block) -> PaymosTransferEvents {
    let block_number = block.number;
    let timestamp = block
        .header
        .as_ref()
        .and_then(|header| header.timestamp.as_ref())
        .map(|ts| ts.seconds.max(0) as u64)
        .unwrap_or(0);

    let succeeded_status = TransactionTraceStatus::Succeeded as i32;
    let mut events = Vec::new();

    for trx in block
        .transaction_traces
        .iter()
        .filter(|tx| tx.status == succeeded_status)
    {
        if trx.hash.len() != 32 {
            continue;
        }

        let Some(receipt) = trx.receipt.as_ref() else {
            continue;
        };

        let tx_hash = format!("0x{}", hex::encode(&trx.hash));

        for log in &receipt.logs {
            if let Some(event) = decode_transfer_log(log, &tx_hash, block_number, timestamp) {
                events.push(event);
            }
        }
    }

    PaymosTransferEvents { events }
}

/// Decodes a single Ethereum receipt log if and only if it is a valid ERC-20
/// `Transfer(address,address,uint256)` event from one of the 5 Paymos Ethereum contracts.
pub fn decode_transfer_log(
    log: &Log,
    tx_hash: &str,
    block_number: u64,
    timestamp: u64,
) -> Option<PaymosTransferEvent> {
    let token = lookup_ethereum_token(&log.address)?;

    let [topic0, topic1, topic2] = log.topics.as_slice() else {
        return None;
    };

    if topic0.as_slice() != TRANSFER_TOPIC0 {
        return None;
    }

    let from = decode_indexed_address(topic1)?;
    let to = decode_indexed_address(topic2)?;
    let amount_bytes: [u8; 32] = log.data.as_slice().try_into().ok()?;
    let (amount_raw, amount_decimal) = format_u256_amount(&amount_bytes, token.decimals);

    Some(PaymosTransferEvent {
        tx_hash: tx_hash.to_string(),
        log_index: log.block_index,
        block_number,
        timestamp,
        token_symbol: token.symbol.to_string(),
        asset_class: token.asset_class.as_str().to_string(),
        contract_address: token.address_hex.to_string(),
        from,
        to,
        amount_raw,
        amount_decimal,
        decimals: token.decimals,
    })
}

/// Decodes an ABI-encoded 32-byte indexed Ethereum `address` topic.
///
/// Rejects slices whose length is not 32 bytes or whose leading 12 padding bytes are non-zero.
fn decode_indexed_address(topic: &[u8]) -> Option<String> {
    let raw: [u8; 32] = topic.try_into().ok()?;
    if raw[..12].iter().any(|&b| b != 0) {
        return None;
    }
    Some(format!("0x{}", hex::encode(&raw[12..])))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decimal::{format_u256_be, scale_decimal_str};
    use crate::tokens::{AssetClass, PAYMOS_ETHEREUM_TOKENS};
    use prost::Message;
    use substreams_ethereum::pb::eth::v2::{BlockHeader, TransactionReceipt, TransactionTrace};

    fn hex_bytes(s: &str) -> Vec<u8> {
        let clean = s.strip_prefix("0x").unwrap_or(s);
        hex::decode(clean).expect("valid test hex literal")
    }

    fn padded_address_topic(addr_hex: &str) -> Vec<u8> {
        let addr = hex_bytes(addr_hex);
        assert_eq!(addr.len(), 20);
        let mut out = vec![0u8; 12];
        out.extend_from_slice(&addr);
        out
    }

    fn u128_word(val: u128) -> Vec<u8> {
        let mut word = [0u8; 32];
        word[16..].copy_from_slice(&val.to_be_bytes());
        word.to_vec()
    }

    /// Computes big-endian 32-byte `uint256` from a decimal integer string for test vectors.
    fn u256_from_dec(dec: &str) -> [u8; 32] {
        let mut out = [0u8; 32];
        for ch in dec.bytes() {
            let digit = u16::from(ch - b'0');
            let mut carry = digit;
            for byte in out.iter_mut().rev() {
                let acc = u16::from(*byte) * 10 + carry;
                *byte = (acc & 0xff) as u8;
                carry = acc >> 8;
            }
            assert_eq!(carry, 0, "decimal literal overflows uint256");
        }
        out
    }

    fn make_transfer_log(
        contract: &str,
        from: &str,
        to: &str,
        data: Vec<u8>,
        block_index: u32,
    ) -> Log {
        Log {
            address: hex_bytes(contract),
            topics: vec![
                TRANSFER_TOPIC0.to_vec(),
                padded_address_topic(from),
                padded_address_topic(to),
            ],
            data,
            index: 0,
            block_index,
            ordinal: 0,
        }
    }

    fn make_block(number: u64, ts_seconds: i64, traces: Vec<TransactionTrace>) -> Block {
        Block {
            number,
            header: Some(BlockHeader {
                timestamp: Some(prost_types::Timestamp {
                    seconds: ts_seconds,
                    nanos: 0,
                }),
                ..Default::default()
            }),
            transaction_traces: traces,
            ..Default::default()
        }
    }

    fn make_tx(hash_hex: &str, status: i32, logs: Vec<Log>) -> TransactionTrace {
        TransactionTrace {
            hash: hex_bytes(hash_hex),
            status,
            receipt: Some(TransactionReceipt {
                logs,
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    #[test]
    fn canonical_token_catalog_matches_paymos_ethereum_mainnet() {
        assert_eq!(PAYMOS_ETHEREUM_TOKENS.len(), 5);

        let expected = [
            (
                "USDT",
                AssetClass::Stablecoin,
                "0xdac17f958d2ee523a2206206994597c13d831ec7",
                6u32,
            ),
            (
                "USDC",
                AssetClass::Stablecoin,
                "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48",
                6u32,
            ),
            (
                "USD1",
                AssetClass::Stablecoin,
                "0x8d0d000ee44948fc98c9b98a4fa4921476f08b0d",
                18u32,
            ),
            (
                "DAI",
                AssetClass::Stablecoin,
                "0x6b175474e89094c44da98b954eedeac495271d0f",
                18u32,
            ),
            (
                "XAUT",
                AssetClass::GoldBacked,
                "0x68749665ff8d2d112fa859aa293f07a622782f38",
                6u32,
            ),
        ];

        for (spec, (sym, cls, addr, dp)) in PAYMOS_ETHEREUM_TOKENS.iter().zip(expected.iter()) {
            assert_eq!(spec.symbol, *sym);
            assert_eq!(spec.asset_class, *cls);
            assert_eq!(spec.address_hex, *addr);
            assert_eq!(format!("0x{}", hex::encode(spec.address)), *addr);
            assert_eq!(spec.decimals, *dp);

            let looked_up = lookup_ethereum_token(&spec.address);
            assert_eq!(looked_up, Some(spec));
        }

        // Strict separation: 4 stablecoins and 1 gold-backed asset.
        let stablecoin_count = PAYMOS_ETHEREUM_TOKENS
            .iter()
            .filter(|t| t.asset_class == AssetClass::Stablecoin)
            .count();
        let gold_count = PAYMOS_ETHEREUM_TOKENS
            .iter()
            .filter(|t| t.asset_class == AssetClass::GoldBacked)
            .count();
        assert_eq!(stablecoin_count, 4);
        assert_eq!(gold_count, 1);
    }

    #[test]
    fn extracts_all_five_paymos_ethereum_contracts_with_exact_scaling() {
        let sender = "0x1111111111111111111111111111111111111111";
        let recipient = "0x2222222222222222222222222222222222222222";
        let tx_hash = "0xaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

        let logs = vec![
            // USDT: 125.500000
            make_transfer_log(
                "0xdac17f958d2ee523a2206206994597c13d831ec7",
                sender,
                recipient,
                u128_word(125_500_000),
                10,
            ),
            // USDC: 0.000001
            make_transfer_log(
                "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48",
                sender,
                recipient,
                u128_word(1),
                11,
            ),
            // USD1: 42.123456789012345678
            make_transfer_log(
                "0x8d0d000ee44948fc98c9b98a4fa4921476f08b0d",
                sender,
                recipient,
                u128_word(42_123_456_789_012_345_678),
                12,
            ),
            // DAI: 1000.000000000000000000
            make_transfer_log(
                "0x6b175474e89094c44da98b954eedeac495271d0f",
                sender,
                recipient,
                u128_word(1_000_000_000_000_000_000_000),
                13,
            ),
            // XAUT: 0.250000 (gold_backed, NOT stablecoin)
            make_transfer_log(
                "0x68749665ff8d2d112fa859aa293f07a622782f38",
                sender,
                recipient,
                u128_word(250_000),
                14,
            ),
        ];

        let block = make_block(
            22_000_000,
            1_760_000_000,
            vec![make_tx(
                tx_hash,
                TransactionTraceStatus::Succeeded as i32,
                logs,
            )],
        );
        let result = extract_paymos_transfers(&block);

        assert_eq!(result.events.len(), 5);

        let expected = [
            (
                "USDT",
                "stablecoin",
                "0xdac17f958d2ee523a2206206994597c13d831ec7",
                "125500000",
                "125.500000",
                6u32,
                10u32,
            ),
            (
                "USDC",
                "stablecoin",
                "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48",
                "1",
                "0.000001",
                6u32,
                11u32,
            ),
            (
                "USD1",
                "stablecoin",
                "0x8d0d000ee44948fc98c9b98a4fa4921476f08b0d",
                "42123456789012345678",
                "42.123456789012345678",
                18u32,
                12u32,
            ),
            (
                "DAI",
                "stablecoin",
                "0x6b175474e89094c44da98b954eedeac495271d0f",
                "1000000000000000000000",
                "1000.000000000000000000",
                18u32,
                13u32,
            ),
            (
                "XAUT",
                "gold_backed",
                "0x68749665ff8d2d112fa859aa293f07a622782f38",
                "250000",
                "0.250000",
                6u32,
                14u32,
            ),
        ];

        for (event, (sym, cls, contract, raw, dec, dp, log_idx)) in
            result.events.iter().zip(expected.iter())
        {
            assert_eq!(event.tx_hash, tx_hash);
            assert_eq!(event.block_number, 22_000_000);
            assert_eq!(event.timestamp, 1_760_000_000);
            assert_eq!(event.log_index, *log_idx);
            assert_eq!(event.token_symbol, *sym);
            assert_eq!(event.asset_class, *cls);
            assert_eq!(event.contract_address, *contract);
            assert_eq!(event.from, sender);
            assert_eq!(event.to, recipient);
            assert_eq!(event.amount_raw, *raw);
            assert_eq!(event.amount_decimal, *dec);
            assert_eq!(event.decimals, *dp);
        }
    }

    #[test]
    fn big_uint256_formatting_handles_boundaries_large_scales_and_edge_inputs() {
        // Zero and decimals == 0
        assert_eq!(format_u256_be(&[0u8; 32]), "0");
        assert_eq!(scale_decimal_str("0", 0), "0");
        assert_eq!(scale_decimal_str("42", 0), "42");
        assert_eq!(scale_decimal_str("0", 6), "0.000000");
        assert_eq!(scale_decimal_str("0", 18), "0.000000000000000000");

        // 10^decimals - 1 and 10^decimals boundaries (6dp and 18dp)
        assert_eq!(scale_decimal_str("999999", 6), "0.999999");
        assert_eq!(scale_decimal_str("1000000", 6), "1.000000");
        assert_eq!(
            scale_decimal_str("999999999999999999", 18),
            "0.999999999999999999"
        );
        assert_eq!(
            scale_decimal_str("1000000000000000000", 18),
            "1.000000000000000000"
        );

        // Large scales: decimals == 78 and decimals == 80
        assert_eq!(scale_decimal_str("1", 78), format!("0.{}1", "0".repeat(77)));
        assert_eq!(scale_decimal_str("1", 80), format!("0.{}1", "0".repeat(79)));

        // Exact chunk boundary: 10^19
        let mut ten19 = [0u8; 32];
        ten19[24..].copy_from_slice(&10_000_000_000_000_000_000u64.to_be_bytes());
        assert_eq!(format_u256_be(&ten19), "10000000000000000000");
        assert_eq!(
            format_u256_amount(&ten19, 18),
            (
                "10000000000000000000".to_string(),
                "10.000000000000000000".to_string()
            )
        );

        // Multi-chunk zero-padding boundaries: 10^38 + 1 and 10^76 + 1
        let dec_38 = format!("1{}1", "0".repeat(37));
        let word_38 = u256_from_dec(&dec_38);
        assert_eq!(format_u256_be(&word_38), dec_38);
        assert_eq!(
            format_u256_amount(&word_38, 18).1,
            format!("1{}.{}1", "0".repeat(20), "0".repeat(17))
        );

        let dec_76 = format!("1{}1", "0".repeat(75));
        let word_76 = u256_from_dec(&dec_76);
        assert_eq!(format_u256_be(&word_76), dec_76);
        assert_eq!(
            format_u256_amount(&word_76, 18).1,
            format!("1{}.{}1", "0".repeat(58), "0".repeat(17))
        );

        // u128::MAX
        let mut u128_max = [0u8; 32];
        u128_max[16..].copy_from_slice(&u128::MAX.to_be_bytes());
        assert_eq!(
            format_u256_be(&u128_max),
            "340282366920938463463374607431768211455"
        );

        // 2^128 (u128::MAX + 1)
        let mut two_pow_128 = [0u8; 32];
        two_pow_128[15] = 1;
        let (raw_128, dec_128) = format_u256_amount(&two_pow_128, 18);
        assert_eq!(raw_128, "340282366920938463463374607431768211456");
        assert_eq!(dec_128, "340282366920938463463.374607431768211456");

        // 2^256 - 1 (maximum possible Solidity uint256)
        let u256_max = [0xffu8; 32];
        let (raw_max, dec_max_18) = format_u256_amount(&u256_max, 18);
        assert_eq!(
            raw_max,
            "115792089237316195423570985008687907853269984665640564039457584007913129639935"
        );
        assert_eq!(
            dec_max_18,
            "115792089237316195423570985008687907853269984665640564039457.584007913129639935"
        );
        let (_, dec_max_6) = format_u256_amount(&u256_max, 6);
        assert_eq!(
            dec_max_6,
            "115792089237316195423570985008687907853269984665640564039457584007913129.639935"
        );

        // Panic-free defensive guards for empty, non-ASCII, non-digit, and huge decimals
        assert_eq!(scale_decimal_str("", 6), "");
        assert_eq!(scale_decimal_str("€1234", 2), "€1234");
        assert_eq!(scale_decimal_str("12ab", 2), "12ab");
        assert_eq!(scale_decimal_str("123", u32::MAX), "123");
    }

    #[test]
    fn rejects_non_paymos_contracts_reverted_txs_short_hashes_and_malformed_logs() {
        let sender = "0x1111111111111111111111111111111111111111";
        let recipient = "0x2222222222222222222222222222222222222222";
        let usdt = "0xdac17f958d2ee523a2206206994597c13d831ec7";
        let weth = "0xc02aaa39b223fe8d0a0e5c4f27ead9083c756cc2";

        // Dirty leading byte in indexed address topic
        let mut dirty_topic1 = padded_address_topic(sender);
        dirty_topic1[0] = 0x01;

        let bad_logs = vec![
            // 1. Non-Paymos ERC-20 contract (WETH)
            make_transfer_log(weth, sender, recipient, u128_word(1_000_000), 1),
            // 2. Short contract address (19 bytes)
            Log {
                address: vec![0xda; 19],
                topics: vec![
                    TRANSFER_TOPIC0.to_vec(),
                    padded_address_topic(sender),
                    padded_address_topic(recipient),
                ],
                data: u128_word(100),
                ..Default::default()
            },
            // 3. Wrong event topic0 (ERC-20 Approval)
            Log {
                address: hex_bytes(usdt),
                topics: vec![
                    hex_bytes("0x8c5be1e5ebec7d5bd14f71427d1e84f3dd0314c0f7b2291e5b200ac8c7c3b925"),
                    padded_address_topic(sender),
                    padded_address_topic(recipient),
                ],
                data: u128_word(100),
                ..Default::default()
            },
            // 4. Too few topics (2 instead of 3)
            Log {
                address: hex_bytes(usdt),
                topics: vec![TRANSFER_TOPIC0.to_vec(), padded_address_topic(sender)],
                data: u128_word(100),
                ..Default::default()
            },
            // 5. Too many topics (4 instead of 3)
            Log {
                address: hex_bytes(usdt),
                topics: vec![
                    TRANSFER_TOPIC0.to_vec(),
                    padded_address_topic(sender),
                    padded_address_topic(recipient),
                    vec![0u8; 32],
                ],
                data: u128_word(100),
                ..Default::default()
            },
            // 6. Short topic1 (20 bytes instead of 32)
            Log {
                address: hex_bytes(usdt),
                topics: vec![
                    TRANSFER_TOPIC0.to_vec(),
                    hex_bytes(sender),
                    padded_address_topic(recipient),
                ],
                data: u128_word(100),
                ..Default::default()
            },
            // 7. Non-zero upper padding in topic1
            Log {
                address: hex_bytes(usdt),
                topics: vec![
                    TRANSFER_TOPIC0.to_vec(),
                    dirty_topic1,
                    padded_address_topic(recipient),
                ],
                data: u128_word(100),
                ..Default::default()
            },
            // 8. Short data (16 bytes instead of 32)
            make_transfer_log(usdt, sender, recipient, vec![0u8; 16], 8),
            // 9. Empty data
            make_transfer_log(usdt, sender, recipient, vec![], 9),
            // 10. Oversized data (64 bytes instead of 32)
            make_transfer_log(usdt, sender, recipient, vec![0u8; 64], 10),
        ];

        let valid_tx = make_tx(
            "0x1111111111111111111111111111111111111111111111111111111111111111",
            TransactionTraceStatus::Succeeded as i32,
            bad_logs,
        );
        // Reverted transaction (status = Reverted) with otherwise valid USDT transfer
        let reverted_tx = make_tx(
            "0x2222222222222222222222222222222222222222222222222222222222222222",
            TransactionTraceStatus::Reverted as i32,
            vec![make_transfer_log(
                usdt,
                sender,
                recipient,
                u128_word(5_000_000),
                11,
            )],
        );
        // Transaction with missing receipt
        let missing_receipt_tx = TransactionTrace {
            hash: hex_bytes("0x3333333333333333333333333333333333333333333333333333333333333333"),
            status: TransactionTraceStatus::Succeeded as i32,
            receipt: None,
            ..Default::default()
        };
        // Transaction with malformed non-32-byte hash
        let short_hash_tx = make_tx(
            "0xdeadbeef",
            TransactionTraceStatus::Succeeded as i32,
            vec![make_transfer_log(
                usdt,
                sender,
                recipient,
                u128_word(5_000_000),
                12,
            )],
        );

        // Block with missing header (timestamp defaults safely to 0)
        let block = Block {
            number: 22_000_001,
            header: None,
            transaction_traces: vec![valid_tx, reverted_tx, missing_receipt_tx, short_hash_tx],
            ..Default::default()
        };

        let result = extract_paymos_transfers(&block);
        assert!(result.events.is_empty());
    }

    #[test]
    fn filter_parses_valid_params_and_fails_closed_on_malformed_segments() {
        let usdt_event = PaymosTransferEvent {
            tx_hash: "0xaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
                .to_string(),
            log_index: 1,
            block_number: 22_000_000,
            timestamp: 1_760_000_000,
            token_symbol: "USDT".to_string(),
            asset_class: "stablecoin".to_string(),
            contract_address: "0xdac17f958d2ee523a2206206994597c13d831ec7".to_string(),
            from: "0x11111111111111111111111111111111111111ab".to_string(),
            to: "0x22222222222222222222222222222222222222cd".to_string(),
            amount_raw: "1000000".to_string(),
            amount_decimal: "1.000000".to_string(),
            decimals: 6,
        };
        let xaut_event = PaymosTransferEvent {
            token_symbol: "XAUT".to_string(),
            asset_class: "gold_backed".to_string(),
            contract_address: "0x68749665ff8d2d112fa859aa293f07a622782f38".to_string(),
            ..usdt_event.clone()
        };

        // Empty or whitespace-only filter passes everything
        let all = TransferFilter::parse("").expect("empty filter valid");
        assert!(all.matches(&usdt_event));
        assert!(all.matches(&xaut_event));
        assert!(TransferFilter::parse("   ").is_ok());

        // Stablecoins only excludes gold-backed XAUT
        let stable_only =
            TransferFilter::parse("asset_class=stablecoin").expect("stablecoin filter valid");
        assert!(stable_only.matches(&usdt_event));
        assert!(!stable_only.matches(&xaut_event));

        // Gold-backed only matches XAUT
        let gold_only =
            TransferFilter::parse("asset_class=gold_backed").expect("gold_backed filter valid");
        assert!(!gold_only.matches(&usdt_event));
        assert!(gold_only.matches(&xaut_event));

        // Symbol + recipient address (mixed-case hex and uppercase 0X prefix normalized)
        let targeted =
            TransferFilter::parse("symbol=usdt,usdc&to=0X22222222222222222222222222222222222222CD")
                .expect("targeted filter valid");
        assert!(targeted.matches(&usdt_event));
        assert!(!targeted.matches(&xaut_event));

        // Sender & bidirectional address filters
        let by_from = TransferFilter::parse("from=0X11111111111111111111111111111111111111AB")
            .expect("from filter valid");
        assert!(by_from.matches(&usdt_event));
        let by_any = TransferFilter::parse("address=0x22222222222222222222222222222222222222CD")
            .expect("address filter valid");
        assert!(by_any.matches(&usdt_event));

        // Fail-closed rejection on empty segments, trailing/consecutive commas, typos, and URL-encoded values
        for invalid in [
            "&",
            "&&",
            "&symbol=USDT",
            "symbol=USDT&",
            "symbol=USDT&&asset_class=stablecoin",
            "symbol=",
            "symbol=USDT,",
            "symbol=,USDT",
            "symbol=USDT,,USDC",
            "symbol=USDT%2CUSDC",
            "symbl=USDT",
            "symbol=ETH",
            "asset_class=fiat",
            "to=0x1234",
            "=USDT",
            "unknown_key=foo",
        ] {
            assert!(
                TransferFilter::parse(invalid).is_err(),
                "expected filter parse error for `{invalid}`"
            );
        }
    }

    #[test]
    fn protobuf_roundtrip_preserves_all_fields() {
        let original = PaymosTransferEvents {
            events: vec![PaymosTransferEvent {
                tx_hash: "0xbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
                    .to_string(),
                log_index: 42,
                block_number: 22_123_456,
                timestamp: 1_765_000_000,
                token_symbol: "XAUT".to_string(),
                asset_class: "gold_backed".to_string(),
                contract_address: "0x68749665ff8d2d112fa859aa293f07a622782f38".to_string(),
                from: "0xaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".to_string(),
                to: "0xcccccccccccccccccccccccccccccccccccccccc".to_string(),
                amount_raw: "1500000".to_string(),
                amount_decimal: "1.500000".to_string(),
                decimals: 6,
            }],
        };

        let encoded = original.encode_to_vec();
        let decoded = PaymosTransferEvents::decode(encoded.as_slice()).expect("valid protobuf");
        assert_eq!(decoded, original);
    }
}
