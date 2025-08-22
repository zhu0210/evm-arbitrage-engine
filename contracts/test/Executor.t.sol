// SPDX-License-Identifier: MIT
pragma solidity ^0.8.13;

import {IERC20} from "@openzeppelin/contracts/token/ERC20/IERC20.sol";
import {IUniswapV2Router02} from "@uniswap/v2-periphery/contracts/interfaces/IUniswapV2Router02.sol";
import {Test, console} from "forge-std/Test.sol";
import {Executor} from "../src/Executor.sol";

interface IWETH is IERC20 {
    function deposit() external payable;

    function withdraw(uint256 wad) external;
}

contract ExecutorTest is Test {
    Executor public executor;
    IWETH WETH = IWETH(0xfFf9976782d46CC05630D1f6eBAb18b2324d6B14);
    IERC20 DAI = IERC20(0xFF34B3d4Aee8ddCd6F9AFFFB6Fe49bD371b8a357);
    address UNISWAP = 0xeE567Fe1712Faf6149d80dA1E6934E354124CfE3;
    address SUSHISWAP = 0xeaBcE3E74EF41FB40024a21Cc2ee2F5dDc615791;

    address OWNER = address(this);
    uint256 constant swapAmount = 1e11 wei;

    function setUp() public {
        executor = new Executor();

        vm.deal(OWNER, 1 ether);
        assertEq(address(OWNER).balance, 1 ether);

        WETH.deposit{value: 0.01 ether}();
        assertEq(WETH.balanceOf(OWNER), 0.01 ether);
        assertEq(address(OWNER).balance, 0.99 ether);
    }

    function test_withdraw() public {
        WETH.approve(address(executor), swapAmount);
        executor.depositTokens(address(WETH), swapAmount);
        assertEq(WETH.balanceOf(address(executor)), swapAmount);

        executor.withdrawWethAndEth();

        console.log(WETH.balanceOf(address(executor)));
        console.log(DAI.balanceOf(address(executor)));
        console.log(WETH.balanceOf(OWNER));
        console.log(DAI.balanceOf(OWNER));
        console.log(address(OWNER).balance);
    }

    function test_uniswap() public {
        WETH.approve(address(executor), swapAmount);
        executor.depositTokens(address(WETH), swapAmount);

        assertEq(WETH.balanceOf(address(executor)), swapAmount);

        executor.executeSwapTokensForTokens(
            UNISWAP,
            address(WETH),
            address(DAI),
            swapAmount
        );

        uint256 wethBalance = WETH.balanceOf(address(executor));
        uint256 daiBalance = DAI.balanceOf(address(executor));
        console.log(wethBalance);
        console.log(daiBalance);

        executor.withdrawToken(address(WETH), wethBalance);
        executor.withdrawToken(address(DAI), daiBalance);

        console.log(WETH.balanceOf(address(executor)));
        console.log(DAI.balanceOf(address(executor)));
        console.log(WETH.balanceOf(OWNER));
        console.log(DAI.balanceOf(OWNER));
    }

    function test_sushiswap() public {
        WETH.approve(address(executor), swapAmount);
        executor.depositTokens(address(WETH), swapAmount);

        assertEq(WETH.balanceOf(address(executor)), swapAmount);

        executor.executeSwapTokensForTokens(
            SUSHISWAP,
            address(WETH),
            address(DAI),
            swapAmount
        );

        uint256 wethBalance = WETH.balanceOf(address(executor));
        uint256 daiBalance = DAI.balanceOf(address(executor));
        console.log(wethBalance);
        console.log(daiBalance);

        executor.withdrawToken(address(WETH), wethBalance);
        executor.withdrawToken(address(DAI), daiBalance);

        console.log(WETH.balanceOf(address(executor)));
        console.log(DAI.balanceOf(address(executor)));
        console.log(WETH.balanceOf(OWNER));
        console.log(DAI.balanceOf(OWNER));
    }

    function test_arbitrage() public {
        WETH.approve(address(executor), swapAmount);
        executor.depositTokens(address(WETH), swapAmount);

        assertEq(WETH.balanceOf(address(executor)), swapAmount);
        Executor.ArbitrageSwapStep[] memory steps = new Executor.ArbitrageSwapStep[](2);
        
        steps[0] = Executor.ArbitrageSwapStep({
            router: SUSHISWAP,
            tokenIn: address(WETH),
            tokenOut: address(DAI)
        });
        steps[1] = Executor.ArbitrageSwapStep({
            router: UNISWAP,
            tokenIn: address(DAI),
            tokenOut: address(WETH)
        });

        uint256 profit = executor.executeArbitrage(
            steps,
            swapAmount
        );

        uint256 wethBalance = WETH.balanceOf(address(executor));
        uint256 daiBalance = DAI.balanceOf(address(executor));
        console.log(wethBalance);
        console.log(daiBalance);
        console.log(profit);

        executor.withdrawToken(address(WETH), wethBalance);
        executor.withdrawToken(address(DAI), daiBalance);

        console.log(WETH.balanceOf(address(executor)));
        console.log(DAI.balanceOf(address(executor)));
        console.log(WETH.balanceOf(OWNER));
        console.log(DAI.balanceOf(OWNER));
    }

    receive() external payable {}
}
