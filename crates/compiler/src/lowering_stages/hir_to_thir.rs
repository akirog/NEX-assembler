use crate::errors::CompilerError;
use crate::ir::hir::*;
use crate::ir::operations::Operation;
use crate::ir::thir::*;
use crate::types::type_table::TypeTable;
use crate::types::*;

pub struct HirLowerer {
    pub type_table: TypeTable,
    curr_function_ret: Option<FunctionSignature>,
}


impl HirLowerer {
    pub fn new(type_table: TypeTable) -> Self {
        Self {
            type_table,
            curr_function_ret: None,
        }
    }

    pub fn lower(&mut self, hir: Vec<HirStmt>) -> Result<Vec<ThirStmt>, CompilerError> {
        let mut thir = Vec::new();

        // First, resolve function types
        for stmt in &hir {
            match &stmt.kind {
                HirStmtKind::Item(item) => {
                    match &item.kind {
                        HirItemKind::FunctionDeclaration( function ) => {
                            let mut arg_ids = Vec::with_capacity(function.arguments.len());
                            for arg in &function.arguments {
                                let arg_id = self.type_table.get_written_type_id(&arg.ty);
                                arg_ids.push(arg_id?);
                            }

                            let ret_ty = self.type_table.get_written_type_id(&function.ret_type)?;

                            let ty = FunctionSignature {
                                ret_ty,
                                params: arg_ids,
                            };

                            self.type_table.register_function_type(&function.id, ty);
                        },
                    }
                },
                _ => {}
            }
        }

        for stmt in hir {
            thir.push(self.lower_stmt(stmt)?);
        }

        Ok(thir)
    }

    fn lower_stmt(&mut self, stmt: HirStmt) -> Result<ThirStmt, CompilerError> {
        let kind = match stmt.kind {
            HirStmtKind::Item(item) => {
                ThirStmtKind::Item(Box::new(self.lower_item(*item)?))
            },
            HirStmtKind::VariableDeclaration { symbol_id, value, var_type } => {
                let ty = if let Some(var_type) = var_type {
                    self.type_table.get_written_type_id(&var_type)?
                } else {
                    self.type_table.get_new_unresolved()
                };

                self.type_table.register_symbol_type(&symbol_id, &ty);

                let mut lowered_value = if let Some(value) = value {
                    Some(self.box_expr(*value)?)
                } else {
                    None
                };

                if let Some(value) = &mut lowered_value {
                    let result = self.try_coerce(value, ty);
                    if result.is_err() {
                        return Err(CompilerError::new(stmt.span,
                            &format!("Declaration with mismatched types {} and {}",
                                     self.type_table.type_as_string(&ty),
                                    self.type_table.type_as_string(&value.ty.id)
                            )
                        ))
                    }
                }

                ThirStmtKind::VariableDeclaration { symbol_id, value: lowered_value, ty: Type { id: ty } }
            },
            HirStmtKind::Return { value } => {
                let (value, ty) = if let Some(value) = value {
                    let value = self.lower_expr(*value)?;
                    let ty = value.ty.id;

                    (Some(Box::new(value)), ty)
                } else {
                    (None, self.type_table.get_type_kind_id(&TypeKind::None))
                };

                let curr_signature = &self.curr_function_ret;
                let curr_ret_type = match curr_signature {
                    Some(curr_signature) => curr_signature.ret_ty,
                    None => self.type_table.get_type_kind_id(&TypeKind::None)
                };

                if ty != curr_ret_type {
                    return Err(CompilerError::new(
                        stmt.span, &format!("\
                        Return type does not match function return type.\n\
                        Expected: {},\n\
                        Got: {}",
                        self.type_table.type_as_string(&curr_ret_type),
                        self.type_table.type_as_string(&ty)
                    )))
                }

                ThirStmtKind::Return { value, ty }
            },
            HirStmtKind::Expression(expr) => {
                ThirStmtKind::Expression(self.box_expr(*expr)?)
            },
            HirStmtKind::Semi(stmt) => {
                ThirStmtKind::Semi(self.box_expr(*stmt)?)
            },
            HirStmtKind::Assignment { target, value } => {
                let target = self.lower_expr(*target)?;
                let mut value = self.lower_expr(*value)?;
                
                let result = self.try_coerce(&mut value, target.ty.id);
                if result.is_err() {
                    return Err(CompilerError::new(
                        stmt.span,
                        &format!("Mismatched types in assignment\n\
                        Attempt to assign var with type {} to value with type {}", self.type_table.type_as_string(&target.ty.id), self.type_table.type_as_string(&value.ty.id))
                    ))
                }
                let ty = value.ty.clone();

                ThirStmtKind::Assignment { target: Box::new(target), value: Box::new(value), ty }
            },
            HirStmtKind::AsmBlock { inputs, outputs, lines } => {
                let mut new_inputs = Vec::with_capacity(inputs.len());
                for input in inputs {
                    new_inputs.push((self.lower_expr(input.0)?, input.1));
                }

                let mut new_outputs = Vec::with_capacity(outputs.len());
                for output in outputs {
                    new_outputs.push((self.lower_expr(output.0)?, output.1));
                }

                ThirStmtKind::AsmBlock {
                    inputs: new_inputs,
                    outputs: new_outputs,
                    lines
                }
            }
        };

        Ok(ThirStmt::new(stmt.span, kind))
    }

    fn box_expr(&mut self, expr: HirExpr) -> Result<Box<ThirExpr>, CompilerError> {
        Ok(Box::new(self.lower_expr(expr)?))
    }

    fn lower_expr(&mut self, expr: HirExpr) -> Result<ThirExpr, CompilerError> {
        let (ty, kind) = match expr.kind {
            HirExprKind::String(string) => {
                let char_type = self.type_table.get_type_kind_id(&TypeKind::Char);

                (
                    Type {
                        id: self.type_table.get_type_kind_id(&TypeKind::Array {
                            ty: char_type,
                            len: string.len(),
                        })

                    },
                    ThirExprKind::String(string)
                )
            },
            HirExprKind::Char(char) => {
                (
                    Type {
                        id: self.type_table.get_type_kind_id( &TypeKind::Char)
                    },
                    ThirExprKind::Char(char)
                )
            },
            HirExprKind::Bool(value) => {
                (
                    Type {
                        id: self.type_table.get_type_kind_id(&TypeKind::Bool)
                    },
                    ThirExprKind::Bool(value)
                )
            },
            HirExprKind::Number(value) => {
                (
                    Type {
                        id: self.type_table.get_new_unresolved_num()
                    },
                    ThirExprKind::Number(value)
                )
            },
            HirExprKind::Identifier(id) => {
                let ty = self.type_table.get_symbol_type_id(&id);
                if ty.is_none() {
                    return Err(CompilerError::new(
                        expr.span,
                        "Type of var not found."
                    ))
                }
                let ty = ty.unwrap();


                (
                    Type {
                        id: ty,
                    },
                    ThirExprKind::Identifier(id)
                )
            },
            HirExprKind::FunctionIdentifier(id) => {
                let _signature = self.type_table.get_fn_signature(&id);
                let ty = self.type_table.get_type_kind_id(&TypeKind::Function(id));

                (
                    Type {
                        id: ty,
                    },
                    ThirExprKind::FunctionIdentifier(id)
                )
            }
            HirExprKind::StructLiteral { name, mut fields } => {
                let Some(struct_id) = self.type_table.get_struct_id(&name) else {
                    return Err(CompilerError::new(
                        expr.span,
                        "Unknown struct name"
                    ))
                };
                let struct_definition = self.type_table.get_struct_definition(struct_id);

                // Check all fields are given
                let mut count_matched = 0;
                let given_field_count = fields.len();
                for (i, field_name) in struct_definition.field_names.iter().enumerate() {
                    let position = fields.iter().position(|f| f.name == *field_name);
                    let Some(position) = position else {
                        return Err(CompilerError::new(
                            expr.span,
                            &format!("Missing field: {}", field_name)
                        ))
                    };

                    fields.swap(i, position);

                    count_matched += 1;
                }
                if count_matched != given_field_count {
                    return Err(CompilerError::new(
                        expr.span,
                        "Wrong field count"
                    ))
                }


                let mut lowered_fields = Vec::with_capacity(given_field_count);
                let struct_layout = self.type_table.get_struct_layout(&struct_id);

                for (index, field) in fields.into_iter().enumerate() {
                    let mut lowered_expr = self.lower_expr(*field.value)?;

                    if self.try_coerce(&mut lowered_expr, struct_layout.types[index]).is_err() {
                        return Err(CompilerError::new(
                            field.span,
                            &format!("Mismatched types for struct field: {} and {}", self.type_table.type_as_string(&lowered_expr.ty.id), self.type_table.type_as_string(&struct_layout.types[index]))
                        ))
                    };

                    lowered_fields.push(ThirFieldExpr {
                        name: field.name.clone(),
                        value: Box::new(lowered_expr),
                        span: field.span
                    });
                }


                let type_id = self.type_table.get_struct_type_id(struct_id);
                (
                    Type { id: type_id },
                    ThirExprKind::StructLiteral {
                        ty: struct_id,
                        fields: lowered_fields,
                    }
                )
            },
            HirExprKind::MemberAccess { left, member } => {
                let mut left = self.lower_expr(*left)?;
                left.ty.id = self.type_table.resolve_type(left.ty.id).unwrap();
                match self.type_table.get_type(&left.ty.id) {
                    TypeKind::Struct(id) => {
                        let struct_definition = self.type_table.get_struct_definition(id);
                        let Some(member_idx) = struct_definition.field_idx_from_name(&member) else {
                            return Err(
                                CompilerError::new(
                                    left.span,
                                    "Invalid member access, member does not exist"
                                )
                            )
                        };

                        let member_type = struct_definition.get_field_type(member_idx);

                        (
                            Type { id: member_type },
                            ThirExprKind::MemberAccess {
                                struct_id: id,
                                left: Box::new(left),
                                member: member_idx,
                            }
                        )
                    }
                    TypeKind::Array { len, .. } => {
                        let u32_type = self.type_table.get_type_kind_id(&TypeKind::U32);
                        (
                            Type { id: u32_type },
                            ThirExprKind::Number(len as i32)
                        )
                    }
                    TypeKind::Slice(inner_ty) => {
                        match member.as_str() {
                            "len" => {
                                let u32_ty = self.type_table.get_type_kind_id(&TypeKind::U32);
                                let ptr_ty = self.type_table.get_type_kind_id(&TypeKind::Pointer(u32_ty));
                                let address_expr = ThirExpr::new(
                                    expr.span,
                                    Type { id: ptr_ty },
                                    ThirExprKind::AddressOf(Box::new(left)),
                                );

                                let added_addr = ThirExpr::new(
                                    expr.span,
                                    Type { id: ptr_ty },
                                    ThirExprKind::BinaryOp {
                                        operation: Operation::Add,
                                        left: Box::new(address_expr),
                                        right: Box::new(ThirExpr::new(
                                            expr.span,
                                            Type { id: ptr_ty },
                                            ThirExprKind::Number(4)
                                        )),
                                    },
                                );

                                (
                                    Type { id: u32_ty },
                                    ThirExprKind::Dereference(
                                        Box::new(added_addr)
                                    ),
                                )
                            },
                            "ptr" => {
                                let ptr_ty = self.type_table.get_type_kind_id(&TypeKind::Pointer(inner_ty));
                                let ptr_ptr_ty = self.type_table.get_type_kind_id(&TypeKind::Pointer(ptr_ty));
                                let address_expr = ThirExpr::new(
                                    expr.span,
                                    Type { id: ptr_ptr_ty },
                                    ThirExprKind::AddressOf(Box::new(left)),
                                );

                                (
                                    Type { id: ptr_ty },
                                    ThirExprKind::Dereference(
                                        Box::new(address_expr)
                                    )
                                )
                            },
                            _ => return Err(
                                CompilerError::new(
                                    left.span,
                                    &format!("Invalid member access, invalid member of slice: {}", member)
                                )
                            )
                        }
                    }
                    TypeKind::Pointer(id) => {
                        return Err(match self.type_table.get_type(&id) {
                            TypeKind::Struct(_) => {
                                CompilerError::new(
                                    left.span,
                                    "\
                                    Invalid member access, left type is not a struct.\n\
                                    Did you mean left->member?\
                                    "
                                )
                            }
                            _ => CompilerError::new(
                                left.span,
                                "Invalid member access, left type is not a struct"
                            )
                        })

                    }
                    _ => return Err(
                        CompilerError::new(
                            left.span,
                            "Invalid member access, left type is not a struct"
                        )
                    )
                }
            },
            HirExprKind::ArrayLiteral(items) => {
                let mut lowered_items = Vec::with_capacity(items.len());
                let items_len = items.len();

                let mut ty = self.type_table.get_new_unresolved();
                if items_len > 0 {
                    ty = self.lower_expr(items[0].clone())?.ty.id;

                    for item in items {
                        let item_span = item.span;
                        let mut expr = self.lower_expr(item)?;
                        let result = self.type_table.unify(expr.ty.id, ty);
                        let Ok(resolved_type) = result else {
                            return Err(CompilerError::new(
                                item_span,
                                "Mismatched array types: {} and {}"
                            ))
                        };
                        expr.ty.id = resolved_type;
                        lowered_items.push(expr);
                    }
                }

                let arr_ty = self.type_table.get_type_kind_id( &TypeKind::Array { ty, len: items_len });

                (
                    Type {
                        id: arr_ty,
                    },
                    ThirExprKind::ArrayLiteral(lowered_items)
                )
            },
            HirExprKind::IndexAccess { left, index } => {
                let mut lowered_left = self.box_expr(*left)?;

                lowered_left.ty.id = self.type_table.resolve_type(lowered_left.ty.id).unwrap();
                let Some(indexed_type) = self.type_table.dereference_type(&lowered_left.ty.id) else {
                    return Err(CompilerError::new(
                        lowered_left.span,
                        "Cannot index this type"
                    ))
                };

                (
                    Type {
                        id: indexed_type
                    },
                    ThirExprKind::IndexAccess { left: lowered_left, index: self.box_expr(*index)? }
                )
            },
            HirExprKind::BinaryOp { left, operation, right } => {
                let left = self.lower_expr(*left)?;
                let right = self.lower_expr(*right)?;

                let ty = self.type_table.unify(left.ty.id, right.ty.id);
                if ty.is_err() {
                    return Err(CompilerError::new(
                        left.span.extend(right.span),
                        &format!("Mismatched types in binary expression\nleft: {:?}, right: {:?}", self.type_table.type_as_string(&left.ty.id), self.type_table.type_as_string(&right.ty.id))
                    ))
                };
                let ty = ty.unwrap();

                (
                    Type {
                        id: ty
                    },
                    ThirExprKind::BinaryOp { left: Box::new(left), operation, right: Box::new(right) }
                )
            },
            HirExprKind::UnaryOp { operation, right } => {
                let right = self.lower_expr(*right)?;

                (
                    Type {
                        id: right.ty.id,
                    },
                    ThirExprKind::UnaryOp {
                        operation,
                        right: Box::new(right),
                    }
                )
            },
            HirExprKind::IfExpression { condition, body, else_statements } => {
                let lowered_condition = self.box_expr(*condition)?;
                let lowered_body = Box::new(self.lower_block(*body)?);

                let mut lowered_else_statements = Vec::with_capacity(else_statements.len());
                for els in else_statements {
                    let cond = if let Some(cond) = els.0 {
                        Some(self.box_expr(*cond)?)
                    } else {
                        None
                    };

                    let else_body = Box::new(self.lower_block(*els.1)?);

                    lowered_else_statements.push((cond, else_body));
                }

                (
                    Type {
                        id: self.type_table.get_type_kind_id(&TypeKind::None)
                    },
                    ThirExprKind::IfExpression {
                        condition: lowered_condition,
                        body: lowered_body,
                        else_statements: lowered_else_statements
                    }
                )
            },
            HirExprKind::Continue { value } => {
                if let Some(value) = value {
                    (
                        Type {
                            id: self.type_table.get_type_kind_id(&TypeKind::None)
                        },
                        ThirExprKind::Continue { value: Some(self.box_expr(*value)?) }
                    )
                } else {
                    (
                        Type {
                            id: self.type_table.get_type_kind_id(&TypeKind::None)
                        },
                        ThirExprKind::Continue { value: None }
                    )
                }
            },
            HirExprKind::Break { value } => {
                if let Some(value) = value {
                    (
                        Type {
                            id: self.type_table.get_type_kind_id(&TypeKind::None)
                        },
                        ThirExprKind::Break { value: Some(self.box_expr(*value)?) }
                    )
                } else {
                    (
                        Type {
                            id: self.type_table.get_type_kind_id(&TypeKind::None)
                        },
                        ThirExprKind::Break { value: None }
                    )
                }
            },
            HirExprKind::Loop { body } => {
                (
                    Type {
                        id: self.type_table.get_type_kind_id(&TypeKind::None),
                    },
                    ThirExprKind::Loop { body: Box::new(self.lower_block(*body)?) }
                )
            },
            HirExprKind::Dereference(expr) => {
                let mut expr = self.lower_expr(*expr)?;

                expr.ty.id = self.type_table.resolve_type(expr.ty.id).unwrap();
                let Some(ty) = self.type_table.dereference_type(&expr.ty.id) else {
                    return Err(CompilerError::new(
                        expr.span,
                        &format!("Invalid dereference of type {}.", self.type_table.type_as_string(&expr.ty.id))
                    ))
                };

                (
                    Type {
                        id: ty,
                    },
                    ThirExprKind::Dereference(Box::new(expr))
                )
            },
            HirExprKind::AddressOf(expr) => {
                let expr = self.lower_expr(*expr)?;

                (
                    Type {
                        id: self.type_table.get_type_kind_id(&TypeKind::Pointer(
                            expr.ty.id
                        ))
                    },
                    ThirExprKind::AddressOf(Box::new(expr))
                )
            },
            HirExprKind::FunctionCall { function, mut arguments } => {
                let mut lowered_arguments = Vec::with_capacity(arguments.len());

                let og_func = function.clone();
                let mut new_function = None;


                match function.kind {
                    HirExprKind::MemberAccess { left, member, .. } => {
                        let og_left = left.clone();
                        let mut left = self.lower_expr(*left)?;
                        let Some(new_ty) = self.type_table.resolve_type(left.ty.id) else {
                            return Err(CompilerError::new(function.span, "Could not resolve type"))
                        };
                        left.ty.id = new_ty;

                        match self.type_table.get_type(&left.ty.id) {
                            TypeKind::Struct(id) => {
                                let definition = self.type_table.get_struct_definition(id);

                                if let Some(idx) = definition.method_idx_from_name.get(&member) {
                                    let func_id = definition.method_functions[*idx];
                                    new_function = Some(ThirExpr::new(
                                        function.span,
                                        Type {
                                            id: self.type_table.get_type_kind_id(&TypeKind::Function(func_id))
                                        },
                                        ThirExprKind::FunctionIdentifier(func_id)
                                    ));

                                    let ptr_left = HirExpr::new(
                                        og_left.span,
                                        HirExprKind::AddressOf(og_left),
                                    );
                                    arguments.insert(0, ptr_left);
                                }
                            }
                            _ => { }
                        }
                    }
                    _ => {}
                };

                let function = match new_function {
                    Some(f) => f,
                    None => self.lower_expr(*og_func)?
                };

                let signature = match self.type_table.get_type(&function.ty.id) {
                    TypeKind::Function(id) => self.type_table.get_fn_signature(&id).clone(),
                    TypeKind::FuncPtr(sig) => sig,
                    _ => { return Err(CompilerError::new(
                        function.span,
                        "Cannot call var of this type"
                    ))}
                };

                if signature.params.len() != arguments.len() {
                    return Err(CompilerError::new(
                        function.span,
                        "Wrong param count in function call"
                    ))
                }

                let mut i = 0;
                for arg in arguments {
                    let arg_span = arg.span.clone();
                    let mut lowered_arg = self.lower_expr(arg)?;

                    let result = self.try_coerce(&mut lowered_arg, signature.params[i]);
                    if result.is_err() {
                        return Err(CompilerError::new(
                            arg_span,
                            &format!("Could not coerce types {} and {}", self.type_table.type_as_string(&lowered_arg.ty.id), self.type_table.type_as_string(&signature.params[i]))
                        ))
                    }

                    lowered_arguments.push(lowered_arg);
                    i += 1;
                }


                (
                    Type {
                        id: signature.ret_ty
                    },
                    ThirExprKind::FunctionCall { function: Box::new(function), arguments: lowered_arguments, function_signature: signature }
                )
            },
            HirExprKind::TypeCast { new_type, expr } => {
                (
                    Type {
                        id: self.type_table.get_written_type_id(&new_type)?
                    },
                    self.box_expr(*expr)?.kind
                )
            },
            HirExprKind::BlockExpression(block) => {
                (
                    Type {
                        id: self.type_table.get_type_kind_id(&TypeKind::None)
                    },
                    ThirExprKind::BlockExpression(Box::new(self.lower_block(*block)?))
                )
            }
        };

        Ok(ThirExpr::new(expr.span, ty, kind ))
    }

    fn lower_item(&mut self, item: HirItem) -> Result<ThirItem, CompilerError> {
        let kind = match item.kind {
            HirItemKind::FunctionDeclaration(function) => {
                let mut param_types = Vec::with_capacity(function.arguments.len());
                let mut param_ids = Vec::with_capacity(function.arguments.len());

                for arg in &function.arguments {
                    let arg_ty = self.type_table.get_written_type_id(&arg.ty)?;
                    self.type_table.register_symbol_type(&arg.id, &arg_ty);
                    param_types.push(arg_ty);
                    param_ids.push(arg.id.clone());
                }

                let ret_ty = self.type_table.get_written_type_id(&function.ret_type)?;
                if self.type_table.is_aggregate(&ret_ty) {
                    return Err(CompilerError::new(
                        item.span,
                        "Cannot return an aggregate type yet, pass a pointer to return location instead."
                    ))
                }

                let signature = FunctionSignature {
                    ret_ty,
                    params: param_types,
                };


                self.curr_function_ret = Some(signature.clone());

                self.type_table.register_function_type(&function.id, signature);

                let body = Box::new(self.lower_block(*function.body)?);

                self.curr_function_ret = None;

                ThirItemKind::FunctionDeclaration(ThirFunctionDecl{
                    id: function.id, param_ids, body
                })
            }
        };

        Ok(ThirItem::new(item.span, kind))
    }

    fn lower_block(&mut self, block: HirBlock) -> Result<ThirBlock, CompilerError> {
        let mut statements = Vec::new();

        for statement in block.statements {
            statements.push(self.lower_stmt(statement)?);
        }

        Ok(ThirBlock::new(statements, block.span))
    }

    fn try_coerce(&mut self, expr: &mut ThirExpr, target_type: TypeId) -> Result<(), ()> {
        // If they are the same type, aka can be unified, just return that
        let unified = self.type_table.unify(expr.ty.id, target_type);
        if unified.is_ok() {
            expr.ty.id = unified?;
            return Ok(());
        };


        let resolved = self.type_table.resolve_type(expr.ty.id);
        if resolved.is_none() {
            return Err(())
        };
        expr.ty.id = resolved.unwrap();
        let expr_ty = self.type_table.get_type(&expr.ty.id);


        let target_ty = self.type_table.get_type(&target_type);

        match (expr_ty, target_ty) {
            (TypeKind::Pointer(ptr_id), TypeKind::Slice(slice_id)) => {
                let arr_ty = match self.type_table.get_type(&ptr_id) {
                    TypeKind::Array { ty: arr_ty, ..} => {
                        arr_ty
                    },
                    _ => {
                        println!("wrong inner ptr type: {}", self.type_table.type_as_string(&ptr_id));
                        return Err(())
                    }
                };

                if arr_ty == slice_id {
                    *expr = ThirExpr::new(
                        expr.span,
                        Type { id: target_type },
                        ThirExprKind::ImplicitCoercion {
                            expr: Box::new(expr.clone()),
                            new_type: target_type
                        }
                    );
                    return Ok(());
                };

                Err(())
            },
            _ => Err(())
        }
    }
}
