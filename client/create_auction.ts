import {Connection, Keypair, PublicKey, Transaction, TransactionInstruction, SystemProgram, sendAndConfirmRawTransaction, sendAndConfirmTransaction} from "@solana/web3.js"    
import * as borsh from "borsh"

import fs from "fs";

const PROGRAM_ID = new PublicKey("8Fj5eq8auL4TWonNh7ZJw2iiFvWVrngdbzf2Q8BKJb3N")

const connection = new Connection("http://localhost:8899", "confirmed")

const creator = Keypair.fromSecretKey(Uint8Array.from(JSON.parse(fs.readFileSync("/home/rajesh_g/.config/solana/id.json", "utf-8"))))

const [auctionPDA] = PublicKey.findProgramAddressSync([Buffer.from("auction"), creator.publicKey.toBuffer()], PROGRAM_ID)

const [escrowPDA] = PublicKey.findProgramAddressSync([Buffer.from("escrow"), creator.publicKey.toBuffer()], PROGRAM_ID)

const schema = {
    struct: {
        instruction: "u8",
        end_auction_at: "i64",
        reserve_price: "u64"
    }
}

async function main() {
    // 1. Create account instructions
    const instructionData = borsh.serialize(schema, {
        instruction: 0,
        end_auction_at: BigInt(Math.floor(Date.now() / 1000)) + BigInt(3600),
        reserve_price: BigInt(1000000000)  
    })

    const transactionInstruction = new TransactionInstruction({
        programId: PROGRAM_ID,
    keys: [
            { pubkey: creator.publicKey, isSigner: true, isWritable: true },
            { pubkey: auctionPDA, isSigner: false, isWritable: true },
            { pubkey: escrowPDA, isSigner: false, isWritable: true },
            { pubkey: SystemProgram.programId, isSigner: false, isWritable: false}
        ],
        data: Buffer.from(instructionData)
    })

    const transaction = new Transaction().add(transactionInstruction)

    // console.log("Auction PDA:", auctionPDA.toBase58());
    // console.log("Escrow PDA:", escrowPDA.toBase58());

    // 2. Send transction
    const tx = await sendAndConfirmTransaction(connection, transaction, [creator])
    console.log("Transaction signature: ", tx)
}

main().catch(console.error)