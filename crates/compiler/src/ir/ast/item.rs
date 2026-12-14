use crate::errors::Span;
use crate::ir::ast::block::AstBlock;
use crate::types::written_type::*;
use std::fmt::{Debug, Display, Formatter};


#[derive(Clone)]
pub struct AstItem {
    pub kind: AstItemKind,
    pub span: Span,
}

impl Debug for AstItem {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self)
    }
}

impl Display for AstItem {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match &self.kind {
            AstItemKind::FunctionDeclaration(function) => {
                write!(f, "{}", function)
            },
            AstItemKind::ImplBlock { type_name, functions } => {
                write!(f, "impl {type_name} {{")?;
                for function in functions {
                    write!(f, "\n{}", function.to_string().lines().map(|line| format!("\t{}", line)).collect::<Vec<String>>().join("\n"))?;
                }
                write!(f, "\n}}")
            },
            AstItemKind::TypeDeclaration { name, new_type } => {
                write!(f, "type {} = {};", name, new_type.kind)
            },
            AstItemKind::StructDefinition { name, fields } => {
                write!(f, "struct {} {{", name)?;
                for field in fields {
                    write!(f, " {}", field)?;
                }
                write!(f, "}}")
            },
            AstItemKind::EnumDefinition { name, variants } => {
                write!(f, "enum {} {{", name)?;
                for variant in variants {
                    write!(f, "\t{}", variant)?;
                }
                write!(f, "}}")
            }
        }
    }
}

impl AstItem {
    pub fn new(span: Span, kind: AstItemKind) -> AstItem {
        AstItem { span, kind }
    }
}




#[derive(Clone)]
pub enum AstItemKind {
    /// A function declaration
    FunctionDeclaration(AstFunctionDecl),

    /// An implication block
    ImplBlock {
        type_name: String,
        functions: Vec<AstFunctionDecl>,
    },

    /// Type declaration
    TypeDeclaration {
        name: String,
        new_type: WrittenType,
    },

    /// Struct definition
    StructDefinition {
        name: String,
        fields: Vec<WrittenField>,
    },

    /// Enum definition
    EnumDefinition {
        name: String,
        variants: Vec<String>,
    },
}

#[derive(Clone)]
pub struct AstFunctionDecl {
    pub span: Span,
    pub name: String,
    pub ret_type: WrittenType,
    pub arguments: Vec<WrittenField>,
    pub body: AstBlock,
}

impl Display for AstFunctionDecl {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "fn {}({:?}) -> {} {}", self.name, self.arguments, self.ret_type.kind, self.body)
    }
}