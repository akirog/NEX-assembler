use crate::ir::hir::FunctionId;
use crate::types::type_table::TypeTable;
use crate::types::TypeId;
use std::collections::HashMap;

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct StructDefinition {
    pub name: String,
    pub field_names: Vec<String>,
    pub field_types: Vec<TypeId>,
    pub field_idx_from_name: HashMap<String, usize>,

    pub method_names: Vec<String>,
    pub method_functions: Vec<FunctionId>,
    pub method_idx_from_name: HashMap<String, usize>,
}


impl StructDefinition {
    pub fn empty(name: String) -> Self {
        Self {
            name,
            field_names: Vec::new(),
            field_types: Vec::new(),
            field_idx_from_name: HashMap::new(),

            method_names: Vec::new(),
            method_functions: Vec::new(),
            method_idx_from_name: HashMap::new(),
        }
    }

    pub fn field_idx_from_name(&self, name: &str) -> Option<usize> {
        self.field_idx_from_name.get(name).cloned()
    }

    pub fn get_field_type(&self, idx: usize) -> TypeId {
        self.field_types.get(idx).unwrap().clone()
    }

    pub fn add_field(&mut self, field_name: &str, field_ty: TypeId) {
        if self.field_names.contains(&field_name.to_string()) {
            panic!("Attempted to insert duplicate field name");
        }

        let idx = self.field_names.len();
        self.field_types.push(field_ty);
        self.field_names.push(field_name.to_string());
        self.field_idx_from_name.insert(field_name.to_string(), idx);
    }

    pub fn add_method(&mut self, method_name: &str, func_id: FunctionId) {
        if self.method_names.contains(&method_name.to_string()) {
            panic!("Attempted to insert duplicate method name");
        }

        let idx = self.method_names.len();
        self.method_names.push(method_name.to_string());
        self.method_functions.push(func_id);
        self.method_idx_from_name.insert(method_name.to_string(), idx);
    }
}


impl StructDefinition {
    pub fn pretty_print(&self, type_table: &TypeTable) -> String {
        let mut string = String::new();
        string.push_str(&format!("{}:\n", self.name));
        string.push_str("members:\n");
        for (name, idx) in &self.field_idx_from_name {
            string.push_str(&format!("\t{}: {}\n", name, type_table.type_as_string(&self.field_types[*idx])));
        }

        string.push_str("methods:\n");
        for (name, idx) in &self.method_idx_from_name {
            string.push_str(&format!("\t{}: {}\n", name, self.method_functions[*idx]));
        }

        string.push_str("\n");
        string
    }
}

#[derive(Copy, Clone, Debug, Eq, Hash, PartialEq)]
pub struct StructId(pub usize);



pub struct StructLayout {
    pub offsets: Vec<usize>,
    pub types: Vec<TypeId>,
    pub sizes: Vec<usize>,
}

impl StructLayout {
    pub fn new(offsets: Vec<usize>, types: Vec<TypeId>, sizes: Vec<usize>) -> StructLayout {
        StructLayout {
            offsets,
            types,
            sizes,
        }
    }

    pub fn field_count(&self) -> usize {
        self.offsets.len()
    }
}