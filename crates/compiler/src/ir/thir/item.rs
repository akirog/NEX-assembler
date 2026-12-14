use crate::errors::Span;
use crate::ir::hir::{FunctionId, SymbolId};
use crate::ir::thir::block::ThirBlock;
use crate::types::type_table::TypeTable;
use crate::types::FunctionSignature;
use std::fmt::Debug;

#[derive(Clone, Debug)]
pub struct ThirItem {
    pub kind: ThirItemKind,
    pub span: Span,
}



impl ThirItem {
    pub fn new(span: Span, kind: ThirItemKind) -> ThirItem {
        ThirItem { span, kind }
    }

    pub fn pretty_print(&self, type_table: &TypeTable) -> String {
        match &self.kind {
            ThirItemKind::FunctionDeclaration(function) => {
                let FunctionSignature { params: param_types, .. } = type_table.get_fn_signature(&function.id);
                let args_string = param_types.iter().map(|t| {
                    type_table.type_as_string(t)
                }).collect::<Vec<String>>().join(", ");

                format!("fn {}({:?}) {}", function.id, args_string, function.body.pretty_print(type_table))
            },
        }
    }

}




#[derive(Clone, Debug)]
pub enum ThirItemKind {
    /// A function declaration
    FunctionDeclaration(ThirFunctionDecl),
}


#[derive(Clone, Debug)]
pub struct ThirFunctionDecl {
    pub id: FunctionId,
    pub param_ids: Vec<SymbolId>,
    pub body: Box<ThirBlock>
}