use crate::instruction::AuctionInstruction;
use crate::state::AuctionState;
use borsh::{self, BorshDeserialize};
use solana_program::{
    account_info::{next_account_info, AccountInfo},
    clock::Clock,
    entrypoint::ProgramResult,
    program::{invoke, invoke_signed},
    program_error::ProgramError,
    pubkey::Pubkey,
    rent::Rent,
    system_instruction,
    sysvar::Sysvar,
};

pub fn process_instruction(
    program_id: &Pubkey,
    accounts: &[AccountInfo],
    instruction_data: &[u8],
) -> ProgramResult {
    let instruction = AuctionInstruction::unpack(instruction_data)?;

    match instruction {
        AuctionInstruction::CreateAuction {
            end_auction_at,
            reserve_price,
        } => create_auction(program_id, end_auction_at, reserve_price, accounts),
        AuctionInstruction::PlaceBid { amount } => place_bid(program_id, accounts, amount),
        AuctionInstruction::CloseAuction { amount } => close_auction(program_id, accounts, amount),
    }
}

fn create_auction(
    program_id: &Pubkey,
    end_auction_at: i64,
    reserve_price: u64,
    accounts: &[AccountInfo],
) -> ProgramResult {
    let account_iter = &mut accounts.iter();
    let creator = next_account_info(account_iter)?;
    let auction_state = next_account_info(account_iter)?;
    let escrow = next_account_info(account_iter)?;
    let system_program_account = next_account_info(account_iter)?;

    if !creator.is_signer {
        return Err(ProgramError::MissingRequiredSignature);
    }

    if auction_state.lamports() > 0 {
        return Err(ProgramError::AccountAlreadyInitialized);
    }

    if escrow.lamports() > 0 {
        return Err(ProgramError::AccountAlreadyInitialized);
    }

    let (expected_pda, bump_auction_state) =
        Pubkey::find_program_address(&[b"auction", creator.key.as_ref()], program_id);

    let (expected_pda_escrow, bump_escrow) =
        Pubkey::find_program_address(&[b"escrow", creator.key.as_ref()], program_id);

    let instruction_to_create_auction_state_account = system_instruction::create_account(
        &creator.key,
        &expected_pda,
        Rent::get()?.minimum_balance(88),
        88,
        program_id,
    );

    let instruction_to_create_escrow_account = system_instruction::create_account(
        &creator.key,
        &expected_pda_escrow,
        Rent::get()?.minimum_balance(0),
        0,
        program_id,
    );

    invoke_signed(
        &instruction_to_create_auction_state_account,
        &[
            creator.clone(),
            auction_state.clone(),
            system_program_account.clone(),
        ],
        &[&[b"auction", creator.key.as_ref(), &[bump_auction_state]]],
    )?;

    invoke_signed(
        &instruction_to_create_escrow_account,
        &[
            creator.clone(),
            escrow.clone(),
            system_program_account.clone(),
        ],
        &[&[b"escrow", creator.key.as_ref(), &[bump_escrow]]],
    )?;

    if auction_state.key != &expected_pda {
        return Err(ProgramError::InvalidAccountData);
    }

    let auction_state_data = AuctionState {
        end_auction_at: end_auction_at,
        reserve_price: reserve_price,
        creator_key: *creator.key,
        highest_bid_amount: 0,
        highest_bidder: Pubkey::default(),
    };

    let serialised_data = borsh::to_vec(&auction_state_data)?;

    let mut auction_data = auction_state
        .data
        .try_borrow_mut()
        .map_err(|_| ProgramError::AccountBorrowFailed)?;

    auction_data.copy_from_slice(&serialised_data);

    Ok(())
}

fn place_bid(program_id: &Pubkey, accounts: &[AccountInfo], amount: u64) -> ProgramResult {
    let account_iter = &mut accounts.iter();
    let auction_state = next_account_info(account_iter)?;
    let wallet = next_account_info(account_iter)?;
    let previous_highest_bidder = next_account_info(account_iter)?;
    let escrow_account = next_account_info(account_iter)?;
    let system_program_account = next_account_info(account_iter)?;
    let current_time = Clock::get()?.unix_timestamp;

    //  converting the byte code to normal object for reading and to use the auction_state_data.creator_key to check for expected pda

    let auction_state_data = {
        let deserialise_data = auction_state
            .data
            .try_borrow()
            .map_err(|_| ProgramError::AccountBorrowFailed)?;
        AuctionState::try_from_slice(&deserialise_data)
            .map_err(|_| ProgramError::InvalidAccountData)?
    };

    let (expected_pda_escrow, bump) = Pubkey::find_program_address(
        &[b"escrow", auction_state_data.creator_key.as_ref()],
        program_id,
    );

    let (expected_pda_auction, _bump) = Pubkey::find_program_address(
        &[b"auction", auction_state_data.creator_key.as_ref()],
        program_id,
    );

    // cannot directly compare expected_pda_auction and expected_pad_escrow need to referance it
    if auction_state.key != &expected_pda_auction || escrow_account.key != &expected_pda_escrow {
        return Err(ProgramError::InvalidAccountData);
    }

    // check for timing for placing bid
    if current_time >= auction_state_data.end_auction_at {
        return Err(ProgramError::InvalidArgument);
    }

    if !wallet.is_signer {
        return Err(ProgramError::MissingRequiredSignature);
    }

    if amount < auction_state_data.reserve_price {
        return Err(ProgramError::InvalidArgument);
    }

    if amount <= auction_state_data.highest_bid_amount {
        return Err(ProgramError::InvalidArgument);
    }

    if auction_state_data.highest_bidder != Pubkey::default() {
        if previous_highest_bidder.key == &auction_state_data.highest_bidder {
            // If pubkey of highest_bidder in auction_state_data is default Pubkey::default()
            let instruction_to_transfer = system_instruction::transfer(
                escrow_account.key,
                previous_highest_bidder.key,
                auction_state_data.highest_bid_amount,
            );
            invoke_signed(
                &instruction_to_transfer,
                &[
                    escrow_account.clone(),
                    previous_highest_bidder.clone(),
                    system_program_account.clone(),
                ],
                &[&[b"escrow", auction_state_data.creator_key.as_ref(), &[bump]]],
            )?;
        } else {
            return Err(ProgramError::InvalidAccountData);
        }
    }
    let instruction_transfer_wallet_to_escrow =
        system_instruction::transfer(wallet.key, escrow_account.key, amount);
    invoke(
        &instruction_transfer_wallet_to_escrow,
        &[wallet.clone(), escrow_account.clone()],
    )?;

    // Setting up auction_state after sol transfer
    let auction_state_after_bid = AuctionState {
        end_auction_at: auction_state_data.end_auction_at,
        reserve_price: auction_state_data.reserve_price,
        creator_key: auction_state_data.creator_key,
        highest_bid_amount: amount,
        highest_bidder: *wallet.key,
    };

    let serialized_data_after_bid = borsh::to_vec(&auction_state_after_bid)?;

    let mut auction_data_after_bid = auction_state
        .data
        .try_borrow_mut()
        .map_err(|_| ProgramError::AccountBorrowFailed)?;

    auction_data_after_bid.copy_from_slice(&serialized_data_after_bid);

    Ok(())
}

fn close_auction(program_id: &Pubkey, accounts: &[AccountInfo], _amount: u64) -> ProgramResult {
    let account_iter = &mut accounts.iter();
    let creator = next_account_info(account_iter)?;
    let auction_state = next_account_info(account_iter)?;
    let escrow = next_account_info(account_iter)?;
    let highest_bidder = next_account_info(account_iter)?;
    let system_program_account = next_account_info(account_iter)?;
    let current_time = Clock::get()?.unix_timestamp;

    let deserialise_data = auction_state
        .data
        .try_borrow()
        .map_err(|_| ProgramError::InvalidAccountData)?;
    let auction_state_data = AuctionState::try_from_slice(&deserialise_data)
        .map_err(|_| ProgramError::InvalidAccountData)?;

    let (expect_escrow_pda, bump) = Pubkey::find_program_address(
        &[b"escrow", auction_state_data.creator_key.as_ref()],
        program_id,
    );

    let (expect_auciton_pda, _bump) = Pubkey::find_program_address(
        &[b"auction", auction_state_data.creator_key.as_ref()],
        program_id,
    );

    if !creator.is_signer {
        return Err(ProgramError::MissingRequiredSignature);
    }

    if auction_state.key != &expect_auciton_pda || escrow.key != &expect_escrow_pda {
        return Err(ProgramError::InvalidAccountData);
    }

    if auction_state.owner != program_id {
        return Err(ProgramError::InvalidAccountOwner);
    }

    if current_time <= auction_state_data.end_auction_at {
        return Err(ProgramError::InvalidArgument);
    }

    if highest_bidder.key != &auction_state_data.highest_bidder {
        return Err(ProgramError::InvalidAccountData);
    }

    let instruction_to_transfer = system_instruction::transfer(
        escrow.key,
        creator.key,
        auction_state_data.highest_bid_amount,
    );
    invoke_signed(
        &instruction_to_transfer,
        &[
            escrow.clone(),
            creator.clone(),
            system_program_account.clone(),
        ],
        &[&[b"escrow", auction_state_data.creator_key.as_ref(), &[bump]]],
    )?;

    Ok(())
}
