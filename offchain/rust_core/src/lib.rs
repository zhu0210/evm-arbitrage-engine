pub mod error;

use crate::{
    IExecutor::ArbitrageSuccess,
    error::{Result, RustCoreError},
};
use alloy::{
    primitives::{Address, U256, address, aliases::U112},
    providers::Provider,
    sol,
};

pub const UNISWAP_ADDR: Address = address!("0xeE567Fe1712Faf6149d80dA1E6934E354124CfE3");
pub const SUSHISWAP_ADDR: Address = address!("0xeaBcE3E74EF41FB40024a21Cc2ee2F5dDc615791");

pub const WETH_ADDRESS: Address = address!("0xfFf9976782d46CC05630D1f6eBAb18b2324d6B14");
pub const DAI_ADDRESS: Address = address!("0xFF34B3d4Aee8ddCd6F9AFFFB6Fe49bD371b8a357");

pub const UNISWAP_WETH_DAI_PAIR: Address = address!("0xF62c03E08ada871A0bEb309762E260a7a6a880E6");
pub const SUSHISWAP_WETH_DAI_PAIR: Address = address!("0x734583f62Bb6ACe3c9bA9bd5A53143CA2Ce8C55A");

sol! {
    #[sol(rpc)]
    interface IUniswapV2Roouter02 {
        address public immutable override WETH;
        address public immutable override factory;
        function getAmountsOut(uint amountIn, address[] memory path)
                public
                view
                virtual
                override
                returns (uint[] memory amounts);
        function quote(uint amountA, uint reserveA, uint reserveB) external pure returns (uint amountB);
    }

    #[sol(rpc)]
    interface IUniswapV2Factory {
        function getPair(address tokenA, address tokenB) external view returns (address pair);
    }

    #[sol(rpc)]
    interface IUniswapV2Pair {
        function getReserves() external view returns (uint112 reserve0, uint112 reserve1, uint32 blockTimestampLast);
    }

    #[sol(rpc)]
    interface IExecutor {
        event ArbitrageSuccess(uint256 profit);
        function executeArbitrage(
            address routerIn,
            address routerOut,
            address tokenIn,
            address tokenMid,
            uint256 amountIn
        ) external returns (uint256, uint256);
        function depositEthForWeth() external payable;
    }
    #[sol(rpc)]
    interface IERC20 {
        function balanceOf(address account) external view returns (uint256);
    }
}

pub async fn get_output(
    provider: &impl Provider,
    router_address: Address,
    token_in: Address,
    token_out: Address,
    amount_in: U256,
) -> Result<U256> {
    let router = IUniswapV2Roouter02::new(router_address, provider);

    let result = router
        .getAmountsOut(amount_in, vec![token_in, token_out])
        .call()
        .await?;
    result
        .into_iter()
        .last()
        .ok_or(RustCoreError::EmptyAmouontError(token_in, token_out))
}

pub async fn estimate_arbitrage_gas_cost(
    provider: &impl Provider,
    executor_address: Address,
    router_in: Address,
    router_out: Address,
    token_in: Address,
    token_mid: Address,
    amount_in: U256,
) -> Result<U256> {
    let executor = IExecutor::new(executor_address, provider);
    let arbitrage_request = executor
        .executeArbitrage(router_in, router_out, token_in, token_mid, amount_in)
        .into_transaction_request();
    let (gas_limit, fee_estimation) = tokio::join!(
        provider.estimate_gas(arbitrage_request),
        provider.estimate_eip1559_fees()
    );

    Ok(U256::from(fee_estimation?.max_fee_per_gas) * U256::from(gas_limit?))
}

pub async fn execute_arbitrage(
    provider: &impl Provider,
    executor_address: Address,
    router_in: Address,
    router_out: Address,
    token_in: Address,
    token_mid: Address,
    amount_in: U256,
) {
    let executor = IExecutor::new(executor_address, provider);
    let receipt = match executor
        .executeArbitrage(router_in, router_out, token_in, token_mid, amount_in)
        .send()
        .await
    {
        Ok(tx) => match tx.get_receipt().await {
            Ok(rec) => rec,
            Err(e) => {
                eprintln!("{e}");
                return;
            }
        },
        Err(e) => {
            eprintln!("{e}");
            return;
        }
    };

    match receipt.decoded_log::<IExecutor::ArbitrageSuccess>() {
        Some(value) => {
            let ArbitrageSuccess { profit } = value.data;
            println!("Arbitrage successful, profit {profit}");
        }
        None => {
            println!("Arbitrage unsuccessful");
        }
    };
}

pub async fn get_pair_reserve(
    provider: &impl Provider,
    pair_address: Address,
    token0: Address,
    token1: Address,
) -> Result<(U112, U112)> {
    let pair = IUniswapV2Pair::new(pair_address, provider);
    let result = pair.getReserves().call().await?;
    Ok(if token0 < token1 {
        (result.reserve0, result.reserve1)
    } else {
        (result.reserve1, result.reserve0)
    })
}

pub async fn get_spot() {
    todo!()
}

pub async fn deposit_eth(
    provider: &impl Provider,
    executor_address: Address,
    amount: U256,
) -> Result<U256> {
    let executor = IExecutor::new(executor_address, provider);
    executor
        .depositEthForWeth()
        .value(amount)
        .send()
        .await?
        .get_receipt()
        .await?;
    let balance = IERC20::new(WETH_ADDRESS, provider)
        .balanceOf(executor_address)
        .call()
        .await?;

    Ok(balance)
}
