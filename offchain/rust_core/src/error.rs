use alloy::primitives::Address;
use thiserror::Error;

pub type Result<T, E = RustCoreError> = std::result::Result<T, E>;

#[derive(Error, Debug)]
pub enum RustCoreError {
    #[error(transparent)]
    IoError(#[from] std::io::Error),
    #[error(transparent)]
    TokioJoinError(#[from] tokio::task::JoinError),
    #[error(transparent)]
    SerdeYamlError(#[from] serde_yaml::Error),
    #[error(transparent)]
    AlloyContractError(#[from] alloy::contract::Error),
    #[error(transparent)]
    RPCError(#[from] Box<dyn std::error::Error + Send + Sync + 'static>),
    #[error(transparent)]
    PendingReceiptError(#[from] alloy::providers::PendingTransactionError),
    #[error(transparent)]
    MulticallError(#[from] alloy::providers::MulticallError),
    #[error("Empty Amount output: From {0} To {1}")]
    EmptyAmouontError(Address, Address),
}

impl<T: std::error::Error + Send + Sync + 'static> From<alloy::transports::RpcError<T>>
    for RustCoreError
{
    fn from(value: alloy::transports::RpcError<T>) -> Self {
        Self::RPCError(Box::new(value))
    }
}
