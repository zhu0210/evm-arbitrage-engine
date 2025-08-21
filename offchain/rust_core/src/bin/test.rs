use std::{sync::Arc, time::Duration};

use alloy::{
    primitives::{Address, U256, utils::Unit},
    providers::ProviderBuilder,
    signers::local::PrivateKeySigner,
};
use rust_core::{
    base::{AMM, TokenMapper},
    calculate_best_input, deposit_eth,
    error::Result,
    estimate_arbitrage_gas_cost, execute_arbitrage, find_arbitrage, get_pair_address,
};
use tokio::time::interval;

#[tokio::main]
async fn main() -> Result<()> {
    let signer: PrivateKeySigner = dotenv::var("PRIVATE_KEY").unwrap().parse().unwrap();
    let provider = Arc::new(
        ProviderBuilder::new()
            .wallet(signer)
            .with_call_batching()
            .connect_http(dotenv::var("INFURA_RPC").unwrap().parse().unwrap()),
    );
    let token_mapper = TokenMapper::load_tokens_from_yaml(dotenv::var("TOKEN_CONFIG_FILE").unwrap())?;

    let mut step = interval(Duration::from_secs(20));
    step.tick().await;
    let executor_addr: Address = dotenv::var("EXECUTOR_ADDR").unwrap().parse().unwrap();
    let mut uniswap_pairs =
        get_pair_address(&provider, AMM::Uniswap, token_mapper.get_pairs()).await?;
    let mut sushiswap_pairs =
        get_pair_address(&provider, AMM::Sushiswap, token_mapper.get_pairs()).await?;
    uniswap_pairs.append(&mut sushiswap_pairs);
    let full_pairs = uniswap_pairs;
    let balance = deposit_eth(
        &provider,
        executor_addr,
        Unit::ETHER.wei() / U256::from(100),
    )
    .await?;
    println!("New Balance: {balance}");
    loop {
        let ring = find_arbitrage(provider.clone(), &full_pairs, &token_mapper).await?;
        if let Some(path) = ring {
            println!("Arb: {:?}", path);
            let (best_amount_in, best_est_out) =
                calculate_best_input(Unit::GWEI.wei(), Unit::PWEI.wei(), &path);
            println!("{}", best_amount_in);
            match estimate_arbitrage_gas_cost(&provider, executor_addr, &path, best_amount_in).await
            {
                Ok(c) => {
                    if best_est_out > best_amount_in + c {
                        execute_arbitrage(
                            &provider,
                            executor_addr,
                            path.as_slice(),
                            best_amount_in,
                        )
                        .await;
                    }
                }
                _ => {}
            }
        }
        step.tick().await;
    }
}
