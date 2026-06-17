use borsh::{BorshDeserialize, BorshSerialize};
use solana_program::pubkey::Pubkey;

#[derive(BorshDeserialize, BorshSerialize)]
pub struct AuctionState {
    pub end_auction_at: i64,
    pub reserve_price: u64,
    pub creator_key: Pubkey,
    pub highest_bid_amount: u64,
    pub highest_bidder: Pubkey
}