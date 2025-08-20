use alloy::primitives::Address;
use thiserror::Error;

pub type Result<T, E = RustCoreError> = std::result::Result<T, E>;

#[derive(Error, Debug)]
pub enum RustCoreError {
    #[error(transparent)]
    AlloyContractError(#[from] alloy::contract::Error),
    #[error("Empty Amount output: From {0} To {1}")]
    EmptyAmouontError(Address, Address)
}