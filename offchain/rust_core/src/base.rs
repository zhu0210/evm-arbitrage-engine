use alloy::primitives::{Address, U256};
use rust_decimal::Decimal;

use crate::{
    IExecutor::ArbitrageSwapStep,
    consts::{SUSHISWAP_ADDR, UNISWAP_ADDR},
};

#[derive(Debug, Clone, Copy)]
pub enum AMM {
    Uniswap,
    Sushiswap,
}

impl AMM {
    pub fn get_router(&self) -> Address {
        match self {
            Self::Uniswap => UNISWAP_ADDR,
            Self::Sushiswap => SUSHISWAP_ADDR,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct GraphWeightInfo {
    pub swap: AMM,
    pub ret: Decimal,
    pub reserve0: U256, 
    pub reserve1: U256
}

#[derive(Debug, Clone, Copy)]
pub struct SwapStep {
    pub router: Address,
    pub token_in: Address,
    pub token_out: Address,
    pub reserve_in: U256, 
    pub reserve_out: U256
    
}

impl SwapStep {
    pub fn new(router: Address, token_in: Address, token_out: Address, reserve_in: U256, reserve_out: U256) -> Self {
        Self {
            router,
            token_in,
            token_out,
            reserve_in, 
            reserve_out
        }
    }
}

impl From<SwapStep> for ArbitrageSwapStep {
    fn from(step: SwapStep) -> Self {
        Self {
            router: step.router,
            tokenIn: step.token_in,
            tokenOut: step.token_out,
        }
    }
}
impl From<&SwapStep> for ArbitrageSwapStep {
    fn from(step: &SwapStep) -> Self {
        Self {
            router: step.router,
            tokenIn: step.token_in,
            tokenOut: step.token_out,
        }
    }
}


