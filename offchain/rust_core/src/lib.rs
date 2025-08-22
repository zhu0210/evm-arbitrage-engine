pub mod base;
pub mod consts;
pub mod error;
pub mod graph;
pub mod utils;

use std::{collections::HashMap, sync::Arc};

use crate::{
    IExecutor::ArbitrageSuccess,
    base::{AMM, GraphWeightInfo, SwapPair, SwapStep, TokenMapper},
    consts::WETH_ADDR,
    error::{Result, RustCoreError},
    graph::find_arbitrage_opportunity,
    utils::{calculate_spot, calculate_amount_out_uniswap_v2},
};
use alloy::{
    primitives::{Address, U256, aliases::U112},
    providers::Provider,
    sol,
};
use petgraph::{dot::Dot, graph::DiGraph, visit::EdgeRef};
use rust_decimal::prelude::MathematicalOps;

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
        address[] public allPairs;
        function getPair(address tokenA, address tokenB) external view returns (address pair);
        function allPairsLength() external view returns (uint);
    }

    #[sol(rpc)]
    interface IUniswapV2Pair {
        address public token0;
        address public token1;
        function getReserves() external view returns (uint112 reserve0, uint112 reserve1, uint32 blockTimestampLast);
    }

    #[sol(rpc)]
    interface IExecutor {
        event ArbitrageSuccess(uint256 profit);
        struct ArbitrageSwapStep {
            address router;
            address tokenIn;
            address tokenOut;
        }
        function executeArbitrage(
            ArbitrageSwapStep[] calldata path,
            uint256 amountIn
        ) external returns (uint256);
        function executeFlashArbitrage(
            address loanPool,
            address loanToken,
            uint256 loanAmount,
            ArbitrageSwapStep[] calldata path
        ) external;
        function depositEthForWeth() external payable;
    }
    #[sol(rpc)]
    interface IERC20 {
        function balanceOf(address account) external view returns (uint256);
    }
}

pub async fn get_amount_out_uniswapv2(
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

pub async fn estimate_prepaid_arbitrage_gas_cost(
    provider: &impl Provider,
    executor_address: Address,
    swap_steps: &[SwapStep],
    amount_in: U256,
) -> Result<U256> {
    let executor = IExecutor::new(executor_address, provider);
    let arbitrage_request = executor
        .executeArbitrage(swap_steps.iter().map(From::from).collect(), amount_in)
        .into_transaction_request();
    let (gas_limit, fee_estimation) = tokio::join!(
        provider.estimate_gas(arbitrage_request),
        provider.estimate_eip1559_fees()
    );

    Ok(
        U256::from(fee_estimation?.max_fee_per_gas) * U256::from(gas_limit?) * U256::from(120)
            / U256::from(100),
    )
}

pub async fn execute_prepaid_arbitrage(
    provider: &impl Provider,
    executor_address: Address,
    swap_steps: &[SwapStep],
    amount_in: U256,
) {
    let executor = IExecutor::new(executor_address, provider);
    let receipt = match executor
        .executeArbitrage(swap_steps.iter().map(From::from).collect(), amount_in)
        .send()
        .await
    {
        Ok(tx) => match tx.get_receipt().await {
            Ok(rec) => rec,
            Err(e) => {
                eprintln!("pending error{e:?}");
                return;
            }
        },
        Err(e) => {
            eprintln!("send error{e:?}");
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

pub async fn estimate_flash_arbitrage_gas_cost(
    provider: &impl Provider,
    executor_address: Address,
    loan_pool: Address,
    loan_token: Address,
    swap_steps: &[SwapStep],
    amount_in: U256,
) -> Result<U256> {
    let executor = IExecutor::new(executor_address, provider);
    let arbitrage_request = executor
        .executeFlashArbitrage(
            loan_pool,
            loan_token,
            amount_in,
            swap_steps.iter().map(From::from).collect(),
        )
        .into_transaction_request();
    let (gas_limit, fee_estimation) = tokio::join!(
        provider.estimate_gas(arbitrage_request),
        provider.estimate_eip1559_fees()
    );

    Ok(
        U256::from(fee_estimation?.max_fee_per_gas) * U256::from(gas_limit?) * U256::from(120)
            / U256::from(100),
    )
}

pub async fn execute_flash_arbitrage(
    provider: &impl Provider,
    executor_address: Address,
    loan_pool: Address,
    loan_token: Address,
    swap_steps: &[SwapStep],
    amount_in: U256,
) {
    let executor = IExecutor::new(executor_address, provider);
    let receipt = match executor
        .executeFlashArbitrage(
            loan_pool,
            loan_token,
            amount_in,
            swap_steps.iter().map(From::from).collect(),
        )
        .send()
        .await
    {
        Ok(tx) => match tx.get_receipt().await {
            Ok(rec) => rec,
            Err(e) => {
                eprintln!("pending error{e:?}");
                return;
            }
        },
        Err(e) => {
            eprintln!("send error{e:?}");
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

pub async fn get_token_pair_address(
    provider: &impl Provider,
    amm: AMM,
    pairs: impl Iterator<Item = (Address, Address)>,
) -> Result<Vec<SwapPair>> {
    let all_pairs: Vec<_> = pairs
        .map(|(token_a, token_b)| async move {
            let factory = IUniswapV2Factory::new(amm.get_factory(), &provider);
            factory.getPair(token_a, token_b).call().await
        })
        .collect();
    let all_pairs = futures::future::join_all(all_pairs)
        .await
        .into_iter()
        .filter_map(|res| match res {
            Ok(addr) => {
                if addr != Address::ZERO {
                    Some(SwapPair {
                        swap: amm,
                        pair_addr: addr,
                    })
                } else {
                    None
                }
            }
            Err(e) => {
                eprintln!("Get Pair Address Error :{e}");
                None
            }
        })
        .collect();
    Ok(all_pairs)
}

pub async fn get_pair_and_reserve(
    provider: &impl Provider,
    pair_address: Address,
) -> Result<(Address, Address, U112, U112, u32)> {
    let pair = IUniswapV2Pair::new(pair_address, provider);
    // Multicall impl
    let (token0, token1, reserves) = provider
        .multicall()
        .add(pair.token0())
        .add(pair.token1())
        .add(pair.getReserves())
        .aggregate()
        .await?;

    Ok((
        token0,
        token1,
        reserves.reserve0,
        reserves.reserve1,
        reserves.blockTimestampLast,
    ))
}

pub async fn deposit_eth_for_weth(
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
    let balance = IERC20::new(WETH_ADDR, provider)
        .balanceOf(executor_address)
        .call()
        .await?;

    Ok(balance)
}

pub async fn get_all_pairs(
    provider: Arc<impl Provider>,
    amm: AMM
) -> Result<Vec<Address>> {
    let router = IUniswapV2Roouter02::new(amm.get_router(), &provider);
    let factory_addr = router.factory().call().await?;
    let factory = IUniswapV2Factory::new(factory_addr, &provider);
    let all_pairs_length: usize = factory.allPairsLength().call().await?.to();

    let mut pair_addrs = Vec::with_capacity(all_pairs_length);
    for i in 0..all_pairs_length {
        let p = provider.clone();
        let fut = async move {
            let f = IUniswapV2Factory::new(factory_addr, &p);
            f.allPairs(U256::from(i)).call().await
        };
        pair_addrs.push(fut);
    }

    let pairs: Vec<Address> = futures::future::join_all(pair_addrs)
        .await
        .into_iter()
        .filter_map(|res| match res {
            Ok(addr) => Some(addr),
            Err(e) => {
                eprintln!("Get Pair Address Error :{e}");
                None
            }
        })
        .collect();
    Ok(pairs)
}

pub async fn find_arbitrage(
    provider: Arc<impl Provider>,
    pairs: &[SwapPair],
    token_mapper: &TokenMapper,
) -> Result<Option<Vec<SwapStep>>> {
    let mut graph = DiGraph::<Address, GraphWeightInfo>::new();
    let mut node_map = HashMap::new();
    for pair in pairs {
        let (token0, token1, reserve0, reserve1, _) =
            match get_pair_and_reserve(&provider, pair.pair_addr).await {
                Ok(p) => p,
                Err(e) => {
                    eprintln!("{e:?}");
                    continue;
                }
            };

        node_map
            .entry(token0)
            .or_insert_with(|| graph.add_node(token0));
        node_map
            .entry(token1)
            .or_insert_with(|| graph.add_node(token1));

        let reserve0_decimals = token_mapper.get_decimals(token0).unwrap();
        let reserve1_decimals = token_mapper.get_decimals(token1).unwrap();
        graph.add_edge(
            node_map[&token0],
            node_map[&token1],
            GraphWeightInfo {
                swap: pair.swap,
                ret: -calculate_spot(reserve0, reserve1, reserve0_decimals, reserve1_decimals)
                    .log10(),
                reserve0: U256::from(reserve0),
                reserve1: U256::from(reserve1),
            },
        );
        graph.add_edge(
            node_map[&token1],
            node_map[&token0],
            GraphWeightInfo {
                swap: pair.swap,
                ret: -calculate_spot(reserve1, reserve0, reserve1_decimals, reserve0_decimals)
                    .log10(),
                reserve0: U256::from(reserve1),
                reserve1: U256::from(reserve0),
            },
        );
    }
    println!("{:?}", Dot::new(&graph));
    let graph = Arc::new(graph);
    let g = graph.clone();
    let start_point = node_map[&WETH_ADDR];
    let ring = tokio::task::spawn_blocking(move || {
        let graph_ref: &DiGraph<Address, GraphWeightInfo> = &g;
        let ring = find_arbitrage_opportunity(graph_ref, start_point, |edge| edge.weight().ret);
        ring.map(|v| {
            v.into_iter()
                .map(|re| {
                    SwapStep::new(
                        re.weight().swap.get_router(),
                        *graph.node_weight(re.source()).unwrap(),
                        *graph.node_weight(re.target()).unwrap(),
                        re.weight().reserve0,
                        re.weight().reserve1,
                    )
                })
                .collect()
        })
    })
    .await?;
    Ok(ring)
}

pub fn calculate_best_input(min_input: U256, max_input: U256, steps: &[SwapStep]) -> (U256, U256) {
    let mut left = min_input;
    let mut right = max_input;
    let mut m1 = left + (right - left) / U256::from(3);
    let mut m2 = right - (right - left) / U256::from(3);

    for _ in 0..100 {
        let profit1 = calculate_output(m1, steps) - m1;
        let profit2 = calculate_output(m2, steps) - m2;
        if profit1 < profit2 {
            left = m1;
        } else {
            right = m2;
        }
        m1 = left + (right - left) / U256::from(3);
        m2 = right - (right - left) / U256::from(3);
    }

    let best_amount_in = (m1 + m2) / U256::from(2);
    let best_est_out = calculate_output(best_amount_in, steps);
    (best_amount_in, best_est_out)
}

fn calculate_output(amount_in: U256, steps: &[SwapStep]) -> U256 {
    let mut amount_out = amount_in;
    for step in steps.iter() {
        amount_out = calculate_amount_out_uniswap_v2(amount_out, step.reserve_in, step.reserve_out);
    }
    amount_out
}
