use crate::errors::Span;
use crate::ir::hir::block::HirBlock;
use crate::types::written_type::*;
use std::fmt::{Debug, Display, Formatter};


#[derive(Clone)]
pub struct HirItem {
    pub kind: HirItemKind,
    pub span: Span,
}

impl Debug for HirItem {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self)
    }
}

impl Display for HirItem {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match &self.kind {
            HirItemKind::FunctionDeclaration(function) => {
                write!(f, "{}", function)
            },
        }
    }
}

impl HirItem {
    pub fn new(span: Span, kind: HirItemKind) -> HirItem {
        HirItem { span, kind }
    }
}




#[derive(Clone)]
pub enum HirItemKind {
    /// A function declaration
    FunctionDeclaration(HirFunctionDecl),
}


#[derive(Clone, Copy, Debug, Hash, Eq, PartialEq)]
pub struct FunctionId(pub usize);

impl Display for FunctionId {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "fn_id_{}", self.0)
    }
}

impl FunctionId {
    pub fn get_label(&self) -> String {
        format!("{}", self)
    }
}

#[derive(Clone)]
pub struct HirFunctionDecl {
    pub span: Span,
    pub id: FunctionId,
    pub ret_type: WrittenType,
    pub arguments: Vec<HirWrittenField>,
    pub body: Box<HirBlock>
}

impl Display for HirFunctionDecl {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "fn {:?}({:?}) -> {} {}", self.id, self.arguments, self.ret_type.kind, self.body)
    }
}