use crate::errors::Span;
use crate::ir::hir::{FunctionId, HirBlock};
use crate::ir::operations::*;
use crate::types::written_type::*;
use std::fmt::{Debug, Display, Formatter};

#[derive(Debug, Clone, Eq, Hash, PartialEq)]
pub struct SymbolId(pub uid::IdU32<u32>);

impl Display for SymbolId {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "id_{}", self.0)
    }
}


#[derive(Clone)]
pub struct HirExpr {
    pub kind: HirExprKind,
    pub span: Span,
}

impl HirExpr {
    pub fn new(span: Span, kind: HirExprKind) -> HirExpr {
        HirExpr { kind, span }
    }
}

#[derive(Clone, Debug)]
pub enum HirExprKind {
    /// Number
    Number(i32),

    /// String
    String(String),

    /// Character
    Char(char),

    /// Boolean
    Bool(bool),

    /// Array literal
    ArrayLiteral(Vec<HirExpr>),

    /// An identifier
    Identifier(SymbolId),

    /// A function identifier
    FunctionIdentifier(FunctionId),

    /// A binary operation between two expressions
    BinaryOp { left: Box<HirExpr>, operation: Operation, right: Box<HirExpr> },

    /// A unary operation
    UnaryOp { operation: UnaryOperation, right: Box<HirExpr> },

    /// Address of a variable
    AddressOf(Box<HirExpr>),

    /// Memory dereference of a value, e.g. `*ptr`
    Dereference(Box<HirExpr>),

    /// Struct literal like MyStruct { a: 10 }
    StructLiteral {
        name: String,
        fields: Vec<HirFieldExpr>
    },

    /// Member access like strooct.thing
    MemberAccess {
        left: Box<HirExpr>,
        member: String,
    },

    /// Function call
    FunctionCall { function: Box<HirExpr>, arguments: Vec<HirExpr> },

    /// Index expression
    IndexAccess { left: Box<HirExpr>, index: Box<HirExpr> },

    /// Type cast
    TypeCast { new_type: WrittenType, expr: Box<HirExpr> },

    /// Break
    Break { value: Option<Box<HirExpr>> },

    /// Continue
    Continue { value: Option<Box<HirExpr>> },

    /// An if statement
    IfExpression {
        condition: Box<HirExpr>,
        body: Box<HirBlock>,

        /// Optional else condition, else block
        else_statements: Vec< (Option<Box<HirExpr>>, Box<HirBlock>) >,
    },

    /// Unconditional loop
    Loop {
        body: Box<HirBlock>,
    },

    /// A Block expression
    BlockExpression(Box<HirBlock>),
}


impl Debug for HirExpr {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self)
    }
}

impl Display for HirExpr {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match &self.kind {
            HirExprKind::Number(n) => write!(f, "{}", n),
            HirExprKind::String(s) => write!(f, "{}", s),
            HirExprKind::Char(c) => write!(f, "{}", c),
            HirExprKind::Bool(b) => write!(f, "{}", b),
            HirExprKind::ArrayLiteral(items) => {
                write!(f, "[{}]", items.iter().map(|e| e.to_string()).collect::<String>())
            }
            HirExprKind::Identifier(i) => write!(f, "{}", i),
            HirExprKind::FunctionIdentifier(id) => write!(f, "{}", id),
            HirExprKind::BinaryOp { left, operation, right } => {
                write!(f, "({} {} {})", left, operation, right)
            },
            HirExprKind::UnaryOp { operation, right } => {
                write!(f, "({}{})", operation, right)
            },
            HirExprKind::AddressOf(i) => write!(f, "&{}", i),
            HirExprKind::Dereference(e) => write!(f, "*{}", e),
            HirExprKind::StructLiteral { name,  fields } => {
                write!(f, "{} {{", name)?;
                write!(f, "{}", fields.iter().map(|e| { e.to_string() }).collect::<String>())?;
                write!(f, "}}")
            },
            HirExprKind::MemberAccess { left, member } => {
                write!(f, "({}.{})", left, member)
            }
            HirExprKind::FunctionCall { function, arguments } => {
                write!(f, "{}({})", function, arguments.iter().map(|e| { e.to_string() }).collect::<String>())
            },
            HirExprKind::IndexAccess { left, index } => {
                write!(f, "{}[{}]", left, index)
            },
            HirExprKind::TypeCast {new_type, expr } => {
                write!(f, "{} as {}", expr, new_type.kind)
            },
            HirExprKind::Break { value } => {
                if let Some(value) = value {
                    write!(f, "break {}", value)
                } else {
                    write!(f, "break")
                }
            },
            HirExprKind::Continue { value } => {
                if let Some(value) = value {
                    write!(f, "continue {}", value)
                } else {
                    write!(f, "continue")
                }
            },
            HirExprKind::IfExpression { condition, body, else_statements } => {
                write!(f, "if {} {}", condition, body)?;
                for el in else_statements {
                    write!(f, " else if {:?} {}", el.0, el.1)?;
                };
                write!(f, " end")
            },
            HirExprKind::Loop { body } => {
                write!(f, "loop {}", body)
            },
            HirExprKind::BlockExpression(block) => {
                write!(f, "{}", block)
            }
        }
    }
}


#[derive(Clone, Debug)]
pub struct HirFieldExpr {
    pub name: String,
    pub value: Box<HirExpr>,
    pub span: Span,
}

impl Display for HirFieldExpr {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.name, self.value)
    }
}