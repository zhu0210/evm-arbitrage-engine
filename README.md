# DeFi Arbitrage Bot

This is a 48-hour personal hackathon to touch the practical challenges of DeFi development. This project is a functional, multi-asset arbitrage bot built on the Sepolia testnet.

The goal was not just to build a tool, but to document my iteration process—from setting up the environment and writing a basic contract to implementing more scalable arbitrage detection strategies.

## Core Architecture

- **Off-Chain Bot (Rust):** Models the DEX token ecosystem as a graph, detects opportunities, performs profitability analysis, and executes trades.
- **On-Chain Contract (Solidity):** Smart contract that uses a Flash Loan to provide the capital for arbitrage.
- **Development Stack:** Foundry (Forge/Anvil) for smart contract development and testing, and Alloy for interaction with EVM.

---

## Process

My approach was to build, think of problems, find solutions, and refactor iteratively, with each phase adding up to the previous.

### Phase 1: Basic Swap & Tooling

My first step was to build the basic components and familiarize myself with the modern DeFi toolchain.

- **Problem:** How to programmatically interact with the blockchain and a DeFi protocol like Uniswap.
- **Solution:**
  - Set up Foundry environment.
  - Wrote a simple `Executor.sol` contract to perform a basic token swap. This was an exercise in understanding Solidity's syntax and type system, which felt like a blend of Rust's strictness and Python's flexibility. I found a problem here: who can use the function? How can I make sure only I will handle the tokens in the contract? I found `Ownable` for this.
  - Wrote `Executor.t.sol` test for the executor. Test done on local anvil fork.
  - Built a "scanner" in **Rust**. I started searching with `ethers-rs` but immediately found it was in maintenance mode and switched to **Alloy**, the library from the Foundry team.

### Phase 2: A Two-DEX Arbitrage Bot

With the basics in place, I implemented a classic two-pool arbitrage strategy (WETH/DAI on Uniswap vs. SushiSwap).

- **Problem:** How to identify and execute a simple, direct arbitrage opportunity.
- **Solution:** The Rust bot was extended to:
  - Query the amount out of two different liquidity pools for the same token pair with a pre-determined test amount in.
  - Compare the changes in the amount any profitable discrepancies.
  - Call the on-chain contract to execute the `A -> B -> A'` swap.

### Phase 3: The Scalability Problem & The Graph Abstraction

The two-DEX model didn't scale to multiple assets. A more abstract approach was needed.

- **Problem:** How can I efficiently find the _best_ arbitrage opportunity when there are dozens of tokens and pools?
- **Solution:** I reframed the question by drawing the connections between tokens. Each pair of tokens can be connected by edges, each represent a trading pair in a DEX.
  - Then the problem can be transformed into a weighted directed graph where:
    _ **Nodes** are tokens (WETH, DAI, UNI, etc.).
    _ **Edges** are liquidity pools that connect two tokens.
    - **Edge Weight** are the exchange rate between tokens.

    Then a profitable arbitrage would be a ring which gets a positive return. This is not easy to solve, but if we define the weight to be the negative log price, the problem is equivalent to finding a **negative-weight cycle** in this graph. There are existing algoithms to solve this problem like Bellman-Ford and SPFA. But in this case the edge it self is important as it represent which DEX the trade is on. So I made an adjustment to the algo to store edges instead of nodes. This is highly scalable—adding new tokens or AMMs is as simple as adding new nodes and edges to the graph.

  - The smart contract now receives an array of paths and operates on them iteratively, allowing for longer chains

### Phase 4: Gas Costs & Efficiency

As the system now do longer chains of arbitrage, the gas fee may hinge profit. An on-chain opportunity is only real if it's profitable after transaction fees.

- **Problem:** How to estimate the gas usage of the arbitrage.
- **Solution:**
  - **Pre-flight Check:** Before sending any transaction, the bot uses Alloy's `estimate_gas` feature to get a reliable cost estimate for the arbitrage execution. The trade is only sent if the calculated profit exceeds this gas cost.
  - **RPC Optimization:** Querying `getReserves` for many pools individually is slow and resource-intensive. I integrated the multicall to batch these read-only calls into a single RPC request, improving the data-fetching speed.

### Phase 5: Optimal Input Amount

- **Problem:** The initial strategy relied on spot prices and a fixed input amount, which didn't account for slippage and could lead to sub-optimal profits or even losses on larger trades.
- **Solution:** After identifying a profitable cycle, the bot now precisely determines the optimal input amount to maximize profit.
  - **Local Simulation:** To accurately model the trade execution and slippage, I implemented a local replica of Uniswap V2's `getAmountOut` function.
  - **Optimal Input Search:** Using the locally simulated `getAmountOut` function, the bot employs a **trisect search** algorithm. This numerical method efficiently finds the input amount that yields the maximum profit within the identified arbitrage cycle, making the process significantly faster and more accurate.

### Phase 6: Flash Loans

The initial model required the contract to be pre-funded with capital. This is inefficient.

- **Problem:** How to execute a large trade without needing a large amount of starting capital.
- **Solution:** I used Uniswap V3 flash swap to fund the arbitrage.
  - Borrows WETH from a Uniwap V3 pool.
  - Executes the entire arbitrage cycle found by the off-chain bot.
  - Repays the loan with the required fee.
  - Forwards the remaining profit to the owner's wallet.

### Phase 7: Security Practices

With the core logic completing, I looked into secure concerns in the smart contract.

- **Problem:** How to ensure the contract is safe from common vulnerabilities.
- **Solution:**
  - Used **`SafeERC20`** library to protect against token contracts that don't return a boolean.
  - Ensured all funds are immediately withdrawn to the owner, leaving the contract stateless and with a zero balance between transactions.
  - Reset and re-approve for ERC20.

---

## Technical Stack

- **Smart Contracts:** Solidity, Foundry (Forge, Anvil)
- **Off-Chain Bot:** Rust, Alloy, Tokio
- **Protocols:** Uniswap V2 (for arbitrage execution), Uniswap V3 (for Flash Loans)
- **Libraries:** OpenZeppelin Contracts

## Note

Here is what I have within the 48h time limit. But the project is still expandable, like better slippage control taking other arbitrageurs into consideration, flashbot for MEV protection and so on. I am still interested in this project so I decide not to deploy at this stage. 