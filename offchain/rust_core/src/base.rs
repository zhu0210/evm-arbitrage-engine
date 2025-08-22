use std::{collections::HashMap, path::Path};

use alloy::primitives::{Address, U256};
use itertools::Itertools;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::{
    IExecutor::ArbitrageSwapStep,
    consts::{SUSHISWAP_ADDR, SUSHISWAP_FACTORY, UNISWAP_ADDR, UNISWAP_FACTORY},
    error::Result,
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
    pub fn get_factory(&self) -> Address {
        match self {
            Self::Uniswap => UNISWAP_FACTORY,
            Self::Sushiswap => SUSHISWAP_FACTORY,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SwapPair {
    pub swap: AMM,
    pub pair_addr: Address,
}

#[derive(Debug, Clone, Copy)]
pub struct GraphWeightInfo {
    pub swap: AMM,
    pub ret: Decimal,
    pub reserve0: U256,
    pub reserve1: U256,
}

#[derive(Debug, Clone, Copy)]
pub struct SwapStep {
    pub router: Address,
    pub token_in: Address,
    pub token_out: Address,
    pub reserve_in: U256,
    pub reserve_out: U256,
}

impl SwapStep {
    pub fn new(
        router: Address,
        token_in: Address,
        token_out: Address,
        reserve_in: U256,
        reserve_out: U256,
    ) -> Self {
        Self {
            router,
            token_in,
            token_out,
            reserve_in,
            reserve_out,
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

#[derive(Debug, Serialize, Deserialize)]
pub struct Token {
    name: String,
    decimals: u8,
}

/// Helper struct to extract decimals for a token.
#[derive(Debug, Serialize, Deserialize)]
pub struct TokenMapper {
    mapper: HashMap<Address, Token>,
}

impl TokenMapper {
    pub fn get_decimals(&self, token_addr: Address) -> Option<u8> {
        self.mapper.get(&token_addr).map(|t| t.decimals)
    }

    pub fn get_name(&self, token_addr: Address) -> Option<&str> {
        self.mapper.get(&token_addr).map(|t| t.name.as_str())
    }

    pub fn get_pairs(&self) -> impl Iterator<Item = (Address, Address)> {
        self.mapper
            .keys()
            .copied()
            .combinations(2)
            .map(|v| (v[0], v[1]))
    }
    
    pub fn load_tokens_from_yaml(file_path: impl AsRef<Path>) -> Result<Self> {
        let file_content = std::fs::read_to_string(&file_path)?;
        let mapper: HashMap<Address, Token> = serde_yaml::from_str(&file_content)?;

        Ok(Self { mapper })
    }
}
