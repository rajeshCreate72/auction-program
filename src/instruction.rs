use borsh::{BorshDeserialize, BorshSerialize};
use solana_program::program_error::ProgramError;

#[derive(BorshDeserialize, BorshSerialize)]
pub enum AuctionInstruction {
    CreateAuction {
        end_auction_at: i64,
        reserve_price: u64,
    },
    PlaceBid {
        amount: u64,
    },
    CloseAuction {
        amount: u64,
    },
}

impl AuctionInstruction {
    pub fn unpack(input: &[u8]) -> Result<Self, ProgramError> {
        AuctionInstruction::try_from_slice(input).map_err(|_| ProgramError::InvalidInstructionData)
    }
}
