//! The Kariri compiler: source text in, checked syntax tree and intermediate
//! representation out.

pub mod ast;
pub mod check;
pub mod diagnostic;
pub mod ir;
pub mod lexer;
pub mod lower;
pub mod parser;
pub mod token;
