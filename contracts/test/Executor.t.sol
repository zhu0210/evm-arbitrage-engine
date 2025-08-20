// SPDX-License-Identifier: MIT
pragma solidity ^0.8.13;

import {IERC20} from "@openzeppelin/contracts/token/ERC20/IERC20.sol";
import {IUniswapV2Router02} from "../interfaces/IUniswapV2Router02.sol";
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

    address OWNER = address(this);

    function setUp() public {
        executor = new Executor();

        vm.deal(OWNER, 10 ether);
        assertEq(address(OWNER).balance, 10 ether);

        WETH.deposit{value: 1 ether}();
        assertEq(WETH.balanceOf(OWNER), 1 ether);
        assertEq(address(OWNER).balance, 9 ether);
    }

    function test_uniswap() public {
        WETH.approve(address(executor), 1 ether);
        executor.depositTokens(address(WETH), 1 ether);

        assertEq(WETH.balanceOf(address(executor)), 1 ether);
        
        executor.executeSwapTokensForTokens(UNISWAP, address(WETH), address(DAI), 0.5 ether);
        
        console.log(WETH.balanceOf(address(executor)));
        console.log(DAI.balanceOf(address(executor)));
        
        executor.withdrawToken(address(WETH));
        executor.withdrawToken(address(DAI));
        
        console.log(WETH.balanceOf(address(executor)));
        console.log(DAI.balanceOf(address(executor)));
        console.log(WETH.balanceOf(OWNER));
        console.log(DAI.balanceOf(OWNER));
                
    }
}
