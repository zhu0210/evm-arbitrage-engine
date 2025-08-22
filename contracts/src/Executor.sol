// SPDX-License-Identifier: MIT
pragma solidity ^0.8.13;

import {Ownable} from "@openzeppelin/contracts/access/Ownable.sol";
import {IERC20} from "@openzeppelin/contracts/token/ERC20/IERC20.sol";
import {SafeERC20} from "@openzeppelin/contracts/token/ERC20/utils/SafeERC20.sol";
import {Address} from "@openzeppelin/contracts/utils/Address.sol";
import {IUniswapV2Router02} from "@uniswap/v2-periphery/contracts/interfaces/IUniswapV2Router02.sol";

import {IUniswapV3Pool} from "@uniswap/v3-core/contracts/interfaces/IUniswapV3Pool.sol";
import {IUniswapV3FlashCallback} from "@uniswap/v3-core/contracts/interfaces/callback/IUniswapV3FlashCallback.sol";

interface IWETH is IERC20 {
    function deposit() external payable;

    function withdraw(uint256 wad) external;
}

contract Executor is Ownable, IUniswapV3FlashCallback {
    using SafeERC20 for IERC20;
    using Address for address payable;

    event ArbitrageSuccess(uint256 profit);
    struct ArbitrageSwapStep {
        address router;
        address tokenIn;
        address tokenOut;
    }

    struct FlashParams {
        address loanToken;
        uint256 loanAmount;
        ArbitrageSwapStep[] path;
    }

    constructor() Ownable(msg.sender) {}

    IWETH WETH = IWETH(0xfFf9976782d46CC05630D1f6eBAb18b2324d6B14);

    function depositTokens(address token, uint256 amount) external {
        require(amount > 0, "deposit amout must be greater than 0");
        IERC20(token).safeTransferFrom(msg.sender, address(this), amount);
    }

    function depositEthForWeth() external payable {
        uint256 amount = msg.value;
        require(amount > 0, "deposit amout must be greater than 0");
        WETH.deposit{value: amount}();
    }

    function _swapTokensForTokens(
        address router,
        address tokenIn,
        address tokenOut,
        uint256 amountIn
    ) internal returns (uint256) {
        // https://detectors.auditbase.com/safeapprove-deprecated-erc20
        IERC20(tokenIn).approve(router, 0);
        IERC20(tokenIn).approve(router, amountIn);

        address[] memory path = new address[](2);
        path[0] = tokenIn;
        path[1] = tokenOut;
        uint256[] memory amountOut = IUniswapV2Router02(router).getAmountsOut(
            amountIn,
            path
        );

        uint256[] memory amounts = IUniswapV2Router02(router)
            .swapExactTokensForTokens(
                amountIn,
                (amountOut[1] * 995) / 1000,
                path,
                address(this),
                block.timestamp
            );
        return amounts[1];
    }

    function executeSwapTokensForTokens(
        address router,
        address tokenIn,
        address tokenOut,
        uint256 amountIn
    ) external onlyOwner returns (uint256) {
        return _swapTokensForTokens(router, tokenIn, tokenOut, amountIn);
    }

    function executeArbitrage(
        ArbitrageSwapStep[] calldata path,
        uint256 amountIn
    ) external onlyOwner returns (uint256) {
        return _executeArbitrage(path, amountIn);
    }

    function _executeArbitrage(
        ArbitrageSwapStep[] memory path,
        uint256 amountIn
    ) internal returns (uint256) {
        require(path.length > 0, "Path cannot be empty");
        require(
            path[0].tokenIn == path[path.length - 1].tokenOut,
            "Path must be a ring"
        );
        uint256 amount = amountIn;
        for (uint i = 0; i < path.length; i++) {
            ArbitrageSwapStep memory step = path[i];
            if (i > 0) {
                require(
                    step.tokenIn == path[i - 1].tokenOut,
                    "Invalid token sequence"
                );
            }
            amount = _swapTokensForTokens(
                step.router,
                step.tokenIn,
                step.tokenOut,
                amount
            );
        }
        if (amount > amountIn) {
            uint256 profit = amount - amountIn;
            emit ArbitrageSuccess(profit);
            return profit;
        } else {
            revert("Arbitrage with negative return");
        }
    }

    function executeFlashArbitrage(
        address loanPool,
        address loanToken,
        uint256 loanAmount,
        ArbitrageSwapStep[] calldata path
    ) external onlyOwner {
        IUniswapV3Pool pool = IUniswapV3Pool(loanPool);

        (uint256 amount0, uint256 amount1) = pool.token0() == loanToken
            ? (loanAmount, uint256(0))
            : (uint256(0), loanAmount);
        FlashParams memory params = FlashParams({
            loanToken: loanToken,
            loanAmount: loanAmount,
            path: path
        });
        bytes memory data = abi.encode(params);

        pool.flash(address(this), amount0, amount1, data);
    }

    function uniswapV3FlashCallback(
        uint256 fee0,
        uint256 fee1,
        bytes calldata data
    ) external override {
        FlashParams memory params = abi.decode(data, (FlashParams));
        uint256 amountToRepay = params.loanAmount + (fee0 > 0 ? fee0 : fee1);
        uint256 profit = _executeArbitrage(params.path, params.loanAmount);

        require(
            IERC20(params.loanToken).balanceOf(address(this)) >= amountToRepay,
            "Repayment failed"
        );
        
        IERC20(params.loanToken).safeTransfer(msg.sender, amountToRepay);
        
        if (profit > 0) {
            _withdrawToken(params.loanToken, profit);
        }
    }

    function withdrawToken(address token, uint256 amount) external onlyOwner {
        _withdrawToken(token, amount);
    }

    function _withdrawToken(address token, uint256 amount) internal {
        uint256 balance = IERC20(token).balanceOf(address(this));
        if (balance > amount) {
            IERC20(token).safeTransfer(owner(), amount);
        }
    }

    function _withdrawEth() internal {
        uint256 balance = address(this).balance;
        if (balance > 0) {
            (bool success, ) = owner().call{value: balance}("");
            require(success, "ETH Transfer Failed");
        }
    }

    function withdrawEth() external onlyOwner {
        _withdrawEth();
    }

    function withdrawWethAndEth() external onlyOwner {
        uint256 balance = WETH.balanceOf(address(this));
        if (balance > 0) {
            WETH.withdraw(balance);
        }
        _withdrawEth();
    }

    receive() external payable {}
}
