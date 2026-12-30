//! The Kariri compiler: source text in, checked syntax tree, intermediate
//! representation and LLVM text out.

pub mod ast;
pub mod check;
pub mod clang;
pub mod diagnostic;
pub mod ir;
pub mod lexer;
pub mod llvm;
pub mod lower;
pub mod parser;
pub mod token;
