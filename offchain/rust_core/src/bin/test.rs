use std::time::Duration;

use alloy::{
    primitives::{utils::Unit, U256},
    providers::{Provider, ProviderBuilder},
    signers::local::PrivateKeySigner, sol_types::sol_data::Address,
};
use rust_core::{
    DAI_ADDRESS,  IUniswapV2Roouter02, SUSHISWAP_ADDR, UNISWAP_ADDR, WETH_ADDRESS,
    deposit_eth, error::Result, estimate_arbitrage_gas_cost, execute_arbitrage, get_output,
};
use tokio::time::interval;
const TEST_SIZE: U256 = Unit::PWEI.wei_const();

#[tokio::main]
async fn main() -> Result<()> {
    let signer: PrivateKeySigner = dotenv::var("PRIVATE_KEY").unwrap().parse().unwrap();
    let provider = ProviderBuilder::new()
        .wallet(signer)
        .connect_http(dotenv::var("INFURA_RPC").unwrap().parse().unwrap());
    let mut step = interval(Duration::from_secs(20));
    
    let executor_addr: Address = dotenv::var("EXECUTOR_ADDR").unwrap().parse().unwrap();
    
    let balance = deposit_eth(&provider, executor_addr, Unit::ETHER.wei()/U256::from(100)).await?;
    println!("New Balance: {balance}");
    loop {
        provider
            .multicall()
            .add(IUniswapV2Roouter02::new(SUSHISWAP_ADDR, &provider).factory());
        let (uni_weth_dai, sushi_weth_dai) = tokio::join!(
            get_output(
                &provider,
                UNISWAP_ADDR,
                WETH_ADDRESS,
                DAI_ADDRESS,
                TEST_SIZE
            ),
            get_output(
                &provider,
                SUSHISWAP_ADDR,
                WETH_ADDRESS,
                DAI_ADDRESS,
                TEST_SIZE
            )
        );
        let (uni_sushi_roundtrip, sushi_uni_roundtrip) = tokio::join!(
            get_output(
                &provider,
                SUSHISWAP_ADDR,
                DAI_ADDRESS,
                WETH_ADDRESS,
                uni_weth_dai?
            ),
            get_output(
                &provider,
                UNISWAP_ADDR,
                DAI_ADDRESS,
                WETH_ADDRESS,
                sushi_weth_dai?
            ),
        );
        let uni_sushi_roundtrip = uni_sushi_roundtrip?;
        let sushi_uni_roundtrip = sushi_uni_roundtrip?;

        println!("UNI-SUSHI: {}", uni_sushi_roundtrip);
        println!("SUSHI-UNI: {}", sushi_uni_roundtrip);

        if uni_sushi_roundtrip > TEST_SIZE {
            match estimate_arbitrage_gas_cost(
                &provider,
                executor_addr,
                UNISWAP_ADDR,
                SUSHISWAP_ADDR,
                WETH_ADDRESS,
                DAI_ADDRESS,
                TEST_SIZE,
            )
            .await
            {
                Ok(c) => {
                    if uni_sushi_roundtrip > TEST_SIZE + c {
                        println!("ARB on uni-sushi");
                        execute_arbitrage(
                            &provider,
                            UNISWAP_ADDR,
                            UNISWAP_ADDR,
                            SUSHISWAP_ADDR,
                            WETH_ADDRESS,
                            DAI_ADDRESS,
                            TEST_SIZE,
                        )
                        .await;
                    }
                }
                _ => {}
            }
        } else if sushi_uni_roundtrip > TEST_SIZE {
            match estimate_arbitrage_gas_cost(
                &provider,
                executor_addr,
                SUSHISWAP_ADDR,
                UNISWAP_ADDR,
                WETH_ADDRESS,
                DAI_ADDRESS,
                TEST_SIZE,
            )
            .await
            {
                Ok(c) => {
                    if sushi_uni_roundtrip > TEST_SIZE + c {
                        println!("ARB on sushi-uni");
                        execute_arbitrage(
                            &provider,
                            executor_addr,
                            SUSHISWAP_ADDR,
                            UNISWAP_ADDR,
                            WETH_ADDRESS,
                            DAI_ADDRESS,
                            TEST_SIZE,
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
