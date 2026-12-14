use crate::errors::*;
use crate::ir::ast::*;
use crate::ir::hir::*;
use crate::types::struct_definition::StructDefinition;
use crate::types::type_table::TypeTable;
use crate::types::*;
use std::collections::HashMap;

pub struct AstToHir {
    symbol_table: Vec<HashMap<String, SymbolId>>,
    function_table: HashMap<String, FunctionId>,
    fn_id_counter: usize,
    pub type_table: TypeTable,
    pub main_func: Option<FunctionId>,
}

impl<'ast> AstToHir {
    pub fn new() -> Self {
        Self {
            symbol_table: vec![HashMap::new()],
            function_table: HashMap::new(),
            fn_id_counter: 0,
            type_table: TypeTable::new(),
            main_func: None,
        }
    }

    pub fn lower(&mut self, ast: Vec<AstStmt>) -> Result<Vec<HirStmt>, CompilerError> {
        // First, we collect type definitions in typedef_table and declare the function item names
        for stmt in &ast {
            match &stmt.kind {
                AstStmtKind::Item(item) => {
                    match &item.kind {
                        AstItemKind::FunctionDeclaration(function) => {
                            if self.symbol_table.first().unwrap().contains_key(&function.name) {
                                return Err(CompilerError::new(
                                    item.span,
                                    "Cannot declare two functions with the same name."
                                ))
                            }

                            let id = self.declare_function(&function.name);
                            if function.name == "main" {
                                self.main_func = Some(id)
                            }
                        },
                        AstItemKind::ImplBlock { type_name, functions} => {
                            for function in functions {
                                let method_name = self.get_method_name(type_name, &function.name);

                                if self.symbol_table.first().unwrap().contains_key(&method_name) {
                                    return Err(CompilerError::new(
                                        item.span,
                                        "Cannot declare two methods with the same name."
                                    ))
                                }

                               self.declare_function(&method_name);
                            }
                        }
                        _ => { self.register_typedef(*item.clone())?; }
                    }
                },
                _ => {}
            }
        }

        if self.main_func.is_none() {
            return Err(CompilerError::new(
                Span::new(0, 0),
                "Program has no entry point"
            ))
        }

        // Second, we create the hir which can now fill out the type table and use function names
        // Also resolves sizeof(t) to t.get_size()
        let mut hir = Vec::new();

        for stmt in ast {
            let lowered = self.lower_stmt(stmt)?;
            hir.extend(lowered);
        }

        Ok(hir)
    }

    fn lower_stmt(&mut self, node: AstStmt) -> Result<Vec<HirStmt>, CompilerError> {
        let kind: HirStmtKind = match node.kind {
            AstStmtKind::Assignment { target, value } => {
                HirStmtKind::Assignment {
                    target: Box::new(self.lower_expr(*target)?),
                    value: Box::new(self.lower_expr(*value)?),
                }
            },
            AstStmtKind::VariableDeclaration { name, value, var_type} => {
                let lowered_value = if value.is_none() { None } else { Some(Box::new(self.lower_expr(*value.unwrap())?)) };
                let symbol_id = self.declare_variable(&name);

                // let resolved_type = self.resolve_type(&var_type, node.span, None)?;
                // self.type_table.insert(symbol_id.clone(), resolved_type);

                HirStmtKind::VariableDeclaration {
                    symbol_id,
                    value: lowered_value,
                    var_type: var_type.clone(),
                }
            },
            AstStmtKind::Return { value } => {
                HirStmtKind::Return { value: if value.is_some() { Some(Box::new(self.lower_expr(*value.unwrap())?)) } else { None } }
            },
            AstStmtKind::Item(item) => {
                let items = self.lower_item(*item)?;

                let output = items.into_iter()
                    .map(|item|
                        HirStmt::new(
                            item.span,
                            HirStmtKind::Item(Box::new(item))
                        )
                    ).collect();
                return Ok(output)
            },
            AstStmtKind::Expression(expr) => {
                HirStmtKind::Expression(Box::new(self.lower_expr(*expr)?))
            },
            AstStmtKind::Semi(expr) => {
                HirStmtKind::Semi(Box::new(self.lower_expr(*expr)?))
            },
            AstStmtKind::AsmBlock { inputs, outputs, lines } => {
                let mut new_inputs = Vec::with_capacity(inputs.len());
                for input in inputs {
                    new_inputs.push((self.lower_expr(input.0)?, input.1));
                }

                let mut new_outputs = Vec::with_capacity(outputs.len());
                for output in outputs {
                    new_outputs.push((self.lower_expr(output.0)?, output.1));
                }

                HirStmtKind::AsmBlock {
                    inputs: new_inputs,
                    outputs: new_outputs,
                    lines
                }
            }
        };

        Ok(vec![HirStmt::new(node.span, kind)])
    }

    fn lower_expr(&mut self, node: AstExpr) -> Result<HirExpr, CompilerError> {
        let kind: HirExprKind = match node.kind {
            AstExprKind::Continue { value } => {
                HirExprKind::Continue { value: if value.is_some() { Some(Box::new(self.lower_expr(*value.unwrap())?)) } else { None } }
            },
            AstExprKind::Break { value } => {
                HirExprKind::Break { value: if value.is_some() { Some(Box::new(self.lower_expr(*value.unwrap())?)) } else { None } }
            },
            AstExprKind::Identifier(name) => {
                self.resolve_variable(&name, node.span)?
            },
            AstExprKind::AddressOf(expr) => {
                HirExprKind::AddressOf(Box::new(self.lower_expr(*expr)?))
            },
            AstExprKind::Dereference(ast_node) => {
                HirExprKind::Dereference(Box::new(self.lower_expr(*ast_node)?))
            },
            AstExprKind::StructLiteral { name, fields } => {
                let mut lowered_fields = Vec::new();

                for field in &fields {
                    let value = self.lower_expr(*field.value.clone())?;
                    lowered_fields.push(HirFieldExpr {
                        name: field.name.clone(),
                        value: Box::new(value),
                        span: field.span,
                    });
                }

                HirExprKind::StructLiteral {
                    name,
                    fields: lowered_fields
                }
            },
            AstExprKind::MemberAccess { left, member } => {
                let left = self.lower_expr(*left)?;

                HirExprKind::MemberAccess {
                    left: Box::new(left),
                    member,
                }
            },
            AstExprKind::DerefMemberAccess { left, member } => {
                let left = self.lower_expr(*left)?;

                HirExprKind::MemberAccess {
                    left: Box::new(HirExpr::new(
                        left.span,
                        HirExprKind::Dereference(Box::new(left))
                    )),
                    member,
                }
            },
            AstExprKind::FunctionCall { function, arguments } => {
                let mut lowered_arguments = Vec::with_capacity(arguments.len());
                for arg in arguments {
                    lowered_arguments.push(self.lower_expr(arg)?);
                }

                HirExprKind::FunctionCall {
                    function: Box::new(self.lower_expr(*function)?),
                    arguments: lowered_arguments,
                }
            },
            AstExprKind::ArrayLiteral(items) => {
                let mut lowered_items = Vec::with_capacity(items.len());
                for item in items {
                    lowered_items.push(self.lower_expr(item)?);
                }

                HirExprKind::ArrayLiteral(lowered_items)
            },
            AstExprKind::BinaryOp { left, operation, right} => {
                HirExprKind::BinaryOp {
                    left: Box::new(self.lower_expr(*left)?),
                    operation,
                    right: Box::new(self.lower_expr(*right)?),
                }
            },
            AstExprKind::UnaryOp { operation, right } => {
                HirExprKind::UnaryOp {
                    operation,
                    right: Box::new(self.lower_expr(*right)?)
                }
            }
            AstExprKind::BlockExpression(block) => {

                HirExprKind::BlockExpression(Box::new(self.lower_block(*block)?))
            },
            AstExprKind::IfExpression { condition, body, else_statements } => {
                let mut lowered_else_statements = Vec::with_capacity(else_statements.len());
                for else_statement in else_statements {
                    let lowered_condition = if else_statement.0.is_some() {Some(Box::new(self.lower_expr(*else_statement.0.unwrap())?)) }
                        else { None };

                    lowered_else_statements.push((lowered_condition, Box::new(self.lower_block(*else_statement.1)?)));
                }

                HirExprKind::IfExpression {
                    condition: Box::new(self.lower_expr(*condition)?),
                    body: Box::new(self.lower_block(*body)?),
                    else_statements: lowered_else_statements,
                }
            },
            AstExprKind::Loop { body } => {
                HirExprKind::Loop {
                    body: Box::new(self.lower_block(*body)?),
                }
            },
            AstExprKind::Bool(value) => HirExprKind::Bool(value),
            AstExprKind::Char(value) => HirExprKind::Char(value),
            AstExprKind::String(value) => HirExprKind::String(value),
            AstExprKind::Number(value) => HirExprKind::Number(value),
            AstExprKind::IndexAccess { left, index } => {
                HirExprKind::IndexAccess {
                    left: Box::new(self.lower_expr(*left)?),
                    index: Box::new(self.lower_expr(*index)?),
                }
            },
            AstExprKind::ForLoop { init, condition, update, body } => {
                // A for loop should be lowered to
                // {
                //     init
                //     loop  {
                //         if (condition) { body }
                //         else { break; }
                //         update;
                //     }
                // }

                let lowered_init = self.lower_stmt(*init)?;

                // block node with break
                let else_body = HirBlock::new(
                    vec![
                    HirStmt::new(
                        node.span,
                        HirStmtKind::Semi(
                            Box::new(HirExpr::new(
                                node.span,
                                HirExprKind::Break { value: None }
                            ))
                        )
                    )
                ], node.span);

                let if_stmt = HirStmt::new(
                    node.span,
                    HirStmtKind::Semi(
                        Box::new(HirExpr::new(
                            node.span,
                            HirExprKind::IfExpression {
                                condition: Box::new(self.lower_expr(*condition)?),
                                body: Box::new(self.lower_block(*body)?),
                                else_statements: vec![(None, Box::new(else_body))]
                            }
                        ))
                    )
                );

                let mut stmts = Vec::with_capacity(2);
                stmts.push(if_stmt);
                let lowered_update = self.lower_stmt(*update)?;
                stmts.extend(lowered_update);

                

                let loop_stmt = HirStmt::new(
                    node.span,
                    HirStmtKind::Expression(
                        Box::new(HirExpr::new(
                            node.span,
                            HirExprKind::Loop {
                                body: Box::new(HirBlock::new(
                                    stmts,
                                    node.span
                                ))
                            }
                        ))
                    )
                );

                let mut stmts = Vec::with_capacity(2);
                stmts.extend(lowered_init);
                stmts.push(loop_stmt);

                HirExprKind::BlockExpression(
                    Box::new(HirBlock::new(
                        stmts, node.span
                    ))
                )
            },
            AstExprKind::WhileLoop { condition, body } => {
                // While loops become
                // loop {
                //     if (condition) { body }
                //     else { break; }
                // }

                let else_body = HirBlock::new(
                    vec![
                        HirStmt::new(
                            node.span,
                            HirStmtKind::Semi(
                                Box::new(HirExpr::new(
                                    node.span,
                                    HirExprKind::Break { value: None }
                                ))
                            )
                        )
                    ], node.span);

                let if_stmt = HirStmt::new(
                    node.span,
                    HirStmtKind::Semi(
                        Box::new(HirExpr::new(
                            node.span,
                            HirExprKind::IfExpression {
                                condition: Box::new(self.lower_expr(*condition)?),
                                body: Box::new(self.lower_block(*body)?),
                                else_statements: vec![(None, Box::new(else_body))]
                            }
                        ))
                    )
                );


                HirExprKind::Loop {
                    body: Box::new(HirBlock::new(
                        vec![if_stmt],
                        node.span
                    ))
                }
            }
            AstExprKind::TypeCast { new_type, expr } => {
                    HirExprKind::TypeCast {
                        new_type,
                        expr: Box::new(self.lower_expr(*expr)?),
                    }
            }
        };

        Ok(HirExpr::new(node.span, kind))
    }

    fn lower_item(&mut self, node: AstItem) -> Result<Vec<HirItem>, CompilerError> {
        let items = match node.kind {
            AstItemKind::FunctionDeclaration(function) => {
                let id = self.get_fn_id(&function.name).unwrap();
                return match self.lower_fn(function, id) {
                    Ok(item) => Ok(vec![
                        HirItem::new(
                            item.span,
                            HirItemKind::FunctionDeclaration(item)
                        )]
                    ),
                    Err(e) => Err(e)
                };
            },
            AstItemKind::StructDefinition { name, fields } => {
                let definition = StructDefinition::from_written_types(name.clone(), &fields, &mut self.type_table)?;

                let Some(id) = self.type_table.get_struct_id(&definition.name) else {
                    return Err(CompilerError::new(
                        node.span,
                        "Struct definition not found"
                    ));
                };

                self.type_table.define_struct(id, definition);
                vec![]
            },
            AstItemKind::ImplBlock { type_name, functions } => {
                let Some(_struct_id) = self.type_table.get_struct_id(&type_name) else {
                    return Err(CompilerError::new(
                        node.span,
                        "Invalid identifier, not found."
                    ))
                };

                let mut method_functions = Vec::new();


                for function in functions {
                    let method_name = self.get_method_name(&type_name, &function.name);
                    let id = self.declare_function(&method_name);

                    let lowered_function = self.lower_fn(function, id)?;
                    method_functions.push(HirItem::new(
                        lowered_function.span,
                        HirItemKind::FunctionDeclaration(lowered_function)
                    ));
                };

                method_functions
            },
            AstItemKind::TypeDeclaration { .. } => {
                vec![]
            },
            AstItemKind::EnumDefinition { .. } => {
                vec![]
            }
        };

        Ok(items)
    }

    fn lower_fn(&mut self, mut function: AstFunctionDecl, id: FunctionId) -> Result<HirFunctionDecl, CompilerError> {
        let mut new_fields = Vec::with_capacity(function.arguments.len());
        for arg in &function.arguments {
            let id = self.declare_variable(&arg.name);
            new_fields.push(HirWrittenField {
                id,
                ty: arg.ty.clone(),
                span: arg.span,
            })
        }

        if function.body.statements.is_empty() || !matches!(function.body.statements.last().unwrap().kind, AstStmtKind::Return { .. }) {
            if match &function.ret_type.kind {
                WrittenTypeKind::Identifier(name) if name == "void" => false,
                _ => true,
            } {
                return Err(CompilerError::new(
                    function.span,
                    "Missing return statement"
                ))
            }

            function.body.statements.push(AstStmt::new(
                Span::new(0, 0),
                AstStmtKind::Return {
                    value: None,
                }
            ));
        }

        let lowered_body = Box::new(self.lower_block(function.body)?);

        Ok(
            HirFunctionDecl {
                span: function.span,
                id,
                ret_type: function.ret_type,
                arguments: new_fields,
                body: lowered_body,
            }
        )
    }

    fn lower_block(&mut self, node: AstBlock) -> Result<HirBlock, CompilerError> {
        self.enter_scope();

        let mut lowered_stmts = Vec::with_capacity(node.statements.len());
        for stmt in node.statements {
            lowered_stmts.extend(self.lower_stmt(stmt)?);
        }

        self.pop_scope();

        Ok(HirBlock::new(
            lowered_stmts,
            node.span
        ))
    }



    fn enter_scope(&mut self) {
        self.symbol_table.push(HashMap::new());
    }

    fn pop_scope(&mut self) {
        self.symbol_table.pop();
    }


    fn declare_function(&mut self, name: &str) -> FunctionId {
        let id = FunctionId(self.fn_id_counter);
        self.fn_id_counter += 1;
        self.function_table.insert(name.to_string(), id.clone());
        id
    }

    fn get_fn_id(&self, name: &str) -> Option<FunctionId> {
        self.function_table.get(name).cloned()
    }

    fn declare_variable(&mut self, name: &str) -> SymbolId {
        let id = SymbolId(uid::IdU32::<u32>::new());
        self.symbol_table.last_mut().unwrap().insert(name.to_string(), id.clone());
        id
    }

    fn get_var_id(&self, name: &str) -> Option<SymbolId> {
        for i in (0..self.symbol_table.len()).into_iter().rev() {
            let scope = &self.symbol_table[i];
            if !scope.contains_key(name) { continue; }
            return scope.get(name).cloned();
        }
        None
    }

    fn resolve_variable(&mut self, name: &str, span: Span) -> Result<HirExprKind, CompilerError> {
        let symbol_id = self.get_var_id(&name);
        if let Some(id) = symbol_id {
            return Ok(HirExprKind::Identifier(id));
        }

        let func_id = self.get_fn_id(&name);
        if let Some(id) = func_id {
            return Ok(HirExprKind::FunctionIdentifier(id));
        }


        Err(CompilerError::new(
            span,
            "Invalid identifier, not found."
        ))
    }


    fn register_typedef(&mut self, item: AstItem) -> Result<(), CompilerError> {
        match &item.kind {
            AstItemKind::TypeDeclaration { .. } => {

            },
            AstItemKind::StructDefinition { name, .. } => {
                self.type_table.register_struct(name.clone());
            },
            _ => {}
        };

        Ok(())
    }

    fn get_method_name(&mut self, parent_ty_name: &str, method_name: &str ) -> String {
        parent_ty_name.to_string() + "$" + &method_name.to_string()
    }
}