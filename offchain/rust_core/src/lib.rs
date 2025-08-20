pub mod error;

use crate::error::{Result, RustCoreError};
use alloy::{
    primitives::{Address, U256, address, utils::Unit},
    providers::Provider,
    sol,
};

pub const UNISWAP_ADDR: Address = address!("0xeE567Fe1712Faf6149d80dA1E6934E354124CfE3");
pub const SUSHISWAP_ADDR: Address = address!("0xeaBcE3E74EF41FB40024a21Cc2ee2F5dDc615791");

pub const WETH_ADDRESS: Address = address!("0xfFf9976782d46CC05630D1f6eBAb18b2324d6B14");
pub const DAI_ADDRESS: Address = address!("0xFF34B3d4Aee8ddCd6F9AFFFB6Fe49bD371b8a357");

sol! {
    #[sol(rpc)]
    interface IUniswapV2Roouter02 {
        address public immutable override WETH;
        function getAmountsOut(uint amountIn, address[] memory path)
                public
                view
                virtual
                override
                returns (uint[] memory amounts);
    }
}

pub async fn get_price(
    provider: &impl Provider,
    router_address: Address,
    token_in: Address,
    token_out: Address,
) -> Result<U256> {
    let router = IUniswapV2Roouter02::new(router_address, provider);

    let result = router
        .getAmountsOut(Unit::ETHER.wei(), vec![token_in, token_out])
        .call()
        .await?;
    result
        .into_iter()
        .last()
        .ok_or(RustCoreError::EmptyAmouontError(token_in, token_out))
}
