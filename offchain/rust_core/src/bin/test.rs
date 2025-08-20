use std::time::Duration;

use alloy::providers::ProviderBuilder;
use rust_core::{
    DAI_ADDRESS, SUSHISWAP_ADDR, UNISWAP_ADDR, WETH_ADDRESS, error::Result, get_price,
};
use tokio::time::interval;

#[tokio::main]
async fn main() -> Result<()> {
    let provider =
        ProviderBuilder::new().connect_http(dotenv::var("INFURA_RPC").unwrap().parse().unwrap());
    let mut step = interval(Duration::from_secs(5));
    loop {
        let (uniswap_price, sushiswap_price) = tokio::join!(
            get_price(&provider, UNISWAP_ADDR, WETH_ADDRESS, DAI_ADDRESS),
            get_price(&provider, SUSHISWAP_ADDR, WETH_ADDRESS, DAI_ADDRESS)
        );
        println!("UNI: {}", uniswap_price?);
        println!("SUSHI: {}", sushiswap_price?);

        step.tick().await;
    }
}
