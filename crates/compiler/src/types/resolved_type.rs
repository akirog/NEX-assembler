use crate::types::struct_definition::StructId;
use std::fmt::{Debug, Formatter};
use crate::ir::hir::FunctionId;

#[derive(Copy, Clone, PartialEq, Hash, Eq)]
pub struct TypeId(uid::Id<u16>);
impl TypeId {
    pub fn new() -> TypeId {
        TypeId(uid::Id::new())
    }
}

impl Debug for TypeId {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}


#[derive(Eq, Hash, PartialEq, Clone, Debug)]
pub enum TypeKind {
    U8, U32, I8, I32,
    Bool, Char,
    Pointer(TypeId),
    Slice(TypeId),
    Array { ty: TypeId, len: usize },
    FuncPtr(FunctionSignature),
    Function(FunctionId),
    Struct(StructId),
    /// Gets inferred in the hir -> thir phase
    Unresolved(usize),
    UnresolvedNum(usize),
    /// Void
    None,
    Error,
}

#[derive(Eq, Hash, PartialEq, Clone, Debug)]
pub struct FunctionSignature {
    pub ret_ty: TypeId,
    pub params: Vec<TypeId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Type {
    pub id: TypeId,
}

