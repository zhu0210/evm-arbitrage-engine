use std::{sync::Arc, time::Duration};

use alloy::{
    primitives::{Address, U256, utils::Unit},
    providers::{ProviderBuilder, layers::CallBatchLayer},
    rpc::client::RpcClient,
    signers::local::PrivateKeySigner,
    transports::layers::RetryBackoffLayer,
};
use rust_core::{
    base::{AMM, TokenMapper},
    calculate_best_input,
    consts::{TEST_WETH_USDT_POOL, WETH_ADDRESS},
    error::Result,
    estimate_flash_arbitrage_gas_cost, execute_flash_arbitrage, find_arbitrage, get_pair_address,
};
use tokio::time::interval;

#[tokio::main]
async fn main() -> Result<()> {
    let signer: PrivateKeySigner = dotenv::var("PRIVATE_KEY").unwrap().parse().unwrap();
    let client = RpcClient::builder()
        // limit rate to let rpc breathe
        .layer(RetryBackoffLayer::new(10, 1000, 10))
        .http(dotenv::var("INFURA_RPC").unwrap().parse().unwrap());
    let provider = Arc::new(
        ProviderBuilder::new()
            .wallet(signer)
            .layer(CallBatchLayer::new().wait(Duration::from_millis(10)))
            .connect_client(client),
    );
    let token_mapper =
        TokenMapper::load_tokens_from_yaml(dotenv::var("TOKEN_CONFIG_FILE").unwrap())?;

    let mut step = interval(Duration::from_secs(20));
    step.tick().await;
    let executor_addr: Address = dotenv::var("EXECUTOR_ADDR").unwrap().parse().unwrap();
    let mut uniswap_pairs =
        get_pair_address(&provider, AMM::Uniswap, token_mapper.get_pairs()).await?;
    let mut sushiswap_pairs =
        get_pair_address(&provider, AMM::Sushiswap, token_mapper.get_pairs()).await?;
    uniswap_pairs.append(&mut sushiswap_pairs);
    let full_pairs = uniswap_pairs;

    loop {
        let ring = find_arbitrage(provider.clone(), &full_pairs, &token_mapper).await?;
        if let Some(path) = ring {
            println!("Arb: {:?}", path);
            let (best_amount_in, best_est_out) =
                calculate_best_input(Unit::GWEI.wei(), U256::from(70) * Unit::TWEI.wei(), &path);
            println!("{}", best_amount_in);
            match estimate_flash_arbitrage_gas_cost(
                &provider,
                executor_addr,
                TEST_WETH_USDT_POOL,
                WETH_ADDRESS,
                &path,
                best_amount_in,
            )
            .await
            {
                Ok(c) => {
                    if best_est_out > best_amount_in * U256::from(10001) / U256::from(10000) + c {
                        execute_flash_arbitrage(
                            &provider,
                            executor_addr,
                            TEST_WETH_USDT_POOL,
                            WETH_ADDRESS,
                            &path,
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
