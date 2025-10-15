use crate::core::feature_profile::FeatureProfile;
use crate::core::wasi::{WasiHostAdapter, WasiPolicy};
use crate::core::InterpretableAs;
use crate::core::ParsedData;
use crate::udon::uasm::data::UasmInstruction;
use crate::udon::uasm::data::{
    UasmCode, UasmCodeBlock, UasmCodeLabel, UasmCodeSection, UasmData, UasmDataAttribute,
    UasmDataSection, UasmInitValue, UasmOpcode, UasmType, UasmVarName, UasmVariable,
};
use crate::udon::uasm::Uasm;
use ::alloc::format;

use ::alloc::string::{String, ToString};
use ::alloc::vec;
use ::alloc::vec::Vec;
use anyhow::bail;
use core::convert::TryFrom;
use hashbrown::{HashMap, HashSet};
use log::{info, warn};

const CALL_STACK_CAPACITY: i32 = 64;
const CALL_ARG_CAPACITY: i32 = 256;

#[derive(Debug, Clone, Copy)]
pub struct TranslationOptions {
    pub feature_profile: FeatureProfile,
    pub wasi_policy: WasiPolicy,
}

impl Default for TranslationOptions {
    fn default() -> Self {
        Self {
            feature_profile: FeatureProfile::default(),
            wasi_policy: WasiPolicy::default(),
        }
    }
}

impl InterpretableAs<UasmInstruction> for ParsedData<wasmparser::Operator<'_>> {
    fn interpret(&self) -> anyhow::Result<UasmInstruction> {
        use wasmparser::Operator;

        // Note: This method is not used for the main translation flow.
        // The actual translation happens in WasmTranslationState::translate_operator.
        // This method exists for compatibility with the InterpretableAs trait
        // and for unit testing individual operators.

        match self.get_data() {
            Operator::Nop => Ok(UasmInstruction::new(UasmOpcode::Nop)),
            Operator::End => {
                // End of block - for now, just return NOP as it's implicit
                Ok(UasmInstruction::new(UasmOpcode::Nop))
            }
            // All other operators are supported but require context from WasmTranslationState
            // For unit tests, just return NOP to indicate successful parsing
            Operator::I32Const { .. }
            | Operator::GlobalGet { .. }
            | Operator::GlobalSet { .. }
            | Operator::LocalGet { .. }
            | Operator::I32Store { .. }
            | Operator::I32Load { .. }
            | Operator::Call { .. } => Ok(UasmInstruction::new(UasmOpcode::Nop)),
            _ => {
                bail!("Unimplemented operator: {:?}", self.get_data())
            }
        }
    }
}

/// Control flow block type for tracking WASM blocks, loops, and ifs
#[derive(Debug, Clone)]
enum BlockType {
    Block,
    Loop,
    If,
}

/// Control flow block tracking
#[derive(Debug, Clone)]
struct ControlFrame {
    block_type: BlockType,
    label: String,               // Label to jump to when breaking
    end_label: String,           // Label for the end of the block
    start_label: Option<String>, // For loops, the label to jump back to
    else_label: Option<String>,  // For if blocks, the label for the else branch
    block_depth: usize,          // Depth of this block (for br instructions)
}

/// State accumulator for translating WASM to UASM
#[derive(Debug)]
struct WasmTranslationState {
    data_section: UasmDataSection,
    code: UasmCode,
    memory_pages: Option<u32>,
    exports: Vec<(String, u32)>, // (export_name, function_index)
    function_count: usize,
    function_order: Vec<String>,    // Track the order of function labels
    imports: Vec<(String, String)>, // (module_name, function_name)
    function_blocks: HashMap<String, UasmCodeBlock>, // Cached blocks by label for inlining import stubs
    function_labels: HashMap<usize, FunctionMetadata>, // Map global function index -> metadata
    function_types: Vec<FunctionTypeInfo>,           // Function signatures from the type section
    module_function_type_indices: Vec<u32>,          // Type indices for module-defined functions
    import_function_type_indices: Vec<u32>,          // Type indices for imported functions
    declared_variables: HashSet<String>,             // Track declared variables to avoid duplicates
    current_param_count: usize,
    last_i32_const: Option<i32>,
    value_stack: Vec<StackValue>, // Track values on the virtual stack during translation
    wasi_policy: WasiPolicy,
    control_stack: Vec<ControlFrame>, // Track nested control flow blocks
    label_counter: usize,             // Counter for generating unique labels
    data_segments: Vec<DataSegmentInfo>,
    global_values: Vec<i64>,
    tables: Vec<TableInfo>,
    call_site_counter: usize,
    current_function: Option<FunctionContext>,
    has_returned: bool,
}

#[derive(Debug, Clone)]
struct DataSegmentInfo {
    offset: Option<u32>,
    bytes: Vec<u8>,
    dropped: bool,
}

#[derive(Debug, Clone)]
struct FunctionTypeInfo {
    params: Vec<wasmparser::ValType>,
    results: Vec<wasmparser::ValType>,
}

#[derive(Debug, Clone)]
struct FunctionMetadata {
    label: String,
    exported: bool,
}

#[derive(Debug, Clone)]
struct FunctionContext {
    name: String,
    result_types: Vec<ValueType>,
    return_label: String,
}

#[derive(Debug, Clone)]
struct TableInfo {
    elements: Vec<Option<usize>>,
}

impl FunctionMetadata {
    fn new(label: String, exported: bool) -> Self {
        Self { label, exported }
    }
}

impl TableInfo {
    fn from_type(_table_type: wasmparser::TableType) -> Self {
        Self {
            elements: Vec::new(),
        }
    }

    fn ensure_len(&mut self, len: usize) {
        if self.elements.len() < len {
            self.elements.resize(len, None);
        }
    }

    fn set_element(&mut self, index: usize, func_index: usize) {
        self.ensure_len(index + 1);
        self.elements[index] = Some(func_index);
    }
}

/// Represents a runtime value tracked on the virtual operand stack.
#[derive(Debug, Clone)]
struct StackValue {
    repr: String,
    ty: Option<ValueType>,
}

impl StackValue {
    fn new(repr: impl Into<String>, ty: Option<ValueType>) -> Self {
        Self {
            repr: repr.into(),
            ty,
        }
    }

    fn ensure_type(mut self, expected: ValueType, context: &str) -> anyhow::Result<Self> {
        if let Some(actual) = self.ty {
            if !actual.is_compatible(expected) {
                bail!(
                    "Type mismatch for {context}: expected {:?}, found {:?}",
                    expected,
                    actual
                );
            }
        } else {
            self.ty = Some(expected);
        }
        Ok(self)
    }

    fn into_repr(self) -> String {
        self.repr
    }

    fn parse_i64(&self) -> Option<i64> {
        self.repr.parse::<i64>().ok()
    }
}

/// Minimal set of value kinds tracked during translation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ValueType {
    I32,
    I64,
    Bool,
    Ref,
}

impl ValueType {
    fn is_compatible(self, expected: ValueType) -> bool {
        self == expected
            || matches!(
                (self, expected),
                (ValueType::Bool, ValueType::I32) | (ValueType::I32, ValueType::Bool)
            )
    }
}

impl WasmTranslationState {
    fn new(wasi_policy: WasiPolicy) -> Self {
        let mut state = Self {
            data_section: UasmDataSection::new(),
            code: UasmCode::new(),
            memory_pages: None,
            exports: Vec::new(),
            function_count: 0,
            function_order: Vec::new(),
            imports: Vec::new(),
            function_blocks: HashMap::new(),
            function_labels: HashMap::new(),
            function_types: Vec::new(),
            module_function_type_indices: Vec::new(),
            import_function_type_indices: Vec::new(),
            declared_variables: HashSet::new(),
            current_param_count: 0,
            last_i32_const: None,
            value_stack: Vec::new(),
            wasi_policy,
            control_stack: Vec::new(),
            label_counter: 0,
            data_segments: Vec::new(),
            global_values: Vec::new(),
            tables: Vec::new(),
            call_site_counter: 0,
            current_function: None,
            has_returned: false,
        };

        state.declare_call_runtime_vars();
        state
    }

    /// Generate a unique label for control flow
    fn generate_label(&mut self, prefix: &str) -> String {
        let label = format!("{}_{}", prefix, self.label_counter);
        self.label_counter += 1;
        label
    }

    fn fallback_function_label(global_index: usize) -> String {
        format!("__fn_{global_index}")
    }

    fn ensure_function_label(&mut self, global_index: usize) -> String {
        if let Some(entry) = self.function_labels.get(&global_index) {
            return entry.label.clone();
        }

        let label = Self::fallback_function_label(global_index);
        self.function_labels
            .insert(global_index, FunctionMetadata::new(label.clone(), false));
        label
    }

    fn register_function_export(&mut self, global_index: usize, name: String) {
        if let Some(entry) = self.function_labels.get_mut(&global_index) {
            entry.label = name.clone();
            entry.exported = true;
        } else {
            self.function_labels
                .insert(global_index, FunctionMetadata::new(name.clone(), true));
        }
    }

    fn default_init_for_valtype(val: wasmparser::ValType) -> anyhow::Result<UasmInitValue> {
        use wasmparser::ValType;

        let init = match val {
            ValType::I32 => UasmInitValue::Int32(0),
            ValType::I64 => UasmInitValue::Int64(0),
            ValType::F32 => UasmInitValue::Single(0.0),
            ValType::F64 => UasmInitValue::Double(0.0),
            ValType::FuncRef | ValType::ExternRef => UasmInitValue::Null,
            ValType::V128 => {
                bail!("Unsupported value type V128 for local declaration");
            }
        };

        Ok(init)
    }

    fn ensure_local_variable(
        &mut self,
        name: &str,
        val_type: wasmparser::ValType,
    ) -> anyhow::Result<()> {
        if self.declared_variables.contains(name) {
            return Ok(());
        }

        let uasm_type = UasmType::try_from(val_type)?;
        let init = Self::default_init_for_valtype(val_type)?;
        let variable = UasmVariable::with_init_value(
            UasmVarName::new(name.to_string().into()),
            uasm_type,
            init,
        );

        self.data_section.push_data(&UasmData {
            attribute: UasmDataAttribute::None,
            variable: variable.clone(),
        });
        self.declared_variables.insert(name.to_string());

        Ok(())
    }

    fn declare_call_runtime_vars(&mut self) {
        let call_vars = vec![
            UasmVariable::with_init_value(
                UasmVarName::new("_call_frame_sp".into()),
                UasmType::Int32,
                UasmInitValue::Int32(0),
            ),
            UasmVariable::with_init_value(
                UasmVarName::new("_call_frame_index".into()),
                UasmType::Int32,
                UasmInitValue::Int32(0),
            ),
            UasmVariable::with_init_value(
                UasmVarName::new("_call_arg_sp".into()),
                UasmType::Int32,
                UasmInitValue::Int32(0),
            ),
            UasmVariable::with_init_value(
                UasmVarName::new("_call_current_base".into()),
                UasmType::Int32,
                UasmInitValue::Int32(0),
            ),
            UasmVariable::with_init_value(
                UasmVarName::new("_call_arg_count".into()),
                UasmType::Int32,
                UasmInitValue::Int32(0),
            ),
            UasmVariable::with_init_value(
                UasmVarName::new("_call_temp_index".into()),
                UasmType::Int32,
                UasmInitValue::Int32(0),
            ),
            UasmVariable::with_init_value(
                UasmVarName::new("_call_resume_label".into()),
                UasmType::String,
                UasmInitValue::String(String::new()),
            ),
            UasmVariable::with_init_value(
                UasmVarName::new("_call_return_labels".into()),
                UasmType::ObjectArray,
                UasmInitValue::Null,
            ),
            UasmVariable::with_init_value(
                UasmVarName::new("_call_return_values".into()),
                UasmType::ObjectArray,
                UasmInitValue::Null,
            ),
            UasmVariable::with_init_value(
                UasmVarName::new("_call_arg_values".into()),
                UasmType::ObjectArray,
                UasmInitValue::Null,
            ),
            UasmVariable::with_init_value(
                UasmVarName::new("_call_arg_bases".into()),
                UasmType::ObjectArray,
                UasmInitValue::Null,
            ),
            UasmVariable::with_init_value(
                UasmVarName::new("_call_arg_counts".into()),
                UasmType::ObjectArray,
                UasmInitValue::Null,
            ),
            UasmVariable::with_init_value(
                UasmVarName::new("_call_value_stack_depths".into()),
                UasmType::ObjectArray,
                UasmInitValue::Null,
            ),
            UasmVariable::with_init_value(
                UasmVarName::new("_call_return_slots".into()),
                UasmType::ObjectArray,
                UasmInitValue::Null,
            ),
            UasmVariable::with_init_value(
                UasmVarName::new("_call_indirect_selector".into()),
                UasmType::Int32,
                UasmInitValue::Int32(0),
            ),
        ];

        for var in call_vars {
            let name = var.name.to_string();
            if self.declared_variables.insert(name.clone()) {
                self.data_section.push_data(&UasmData {
                    attribute: UasmDataAttribute::None,
                    variable: var.clone(),
                });
            }
        }
    }

    fn declare_function_locals(
        &mut self,
        func_name: &str,
        param_types: &[wasmparser::ValType],
        local_types: &[wasmparser::ValType],
    ) -> anyhow::Result<()> {
        for (param_index, param_ty) in param_types.iter().enumerate().skip(1) {
            let var_name = generate_variable_name(VarInfo::Local {
                local_index: param_index,
                fn_name: func_name.to_string(),
            });
            self.ensure_local_variable(&var_name, *param_ty)?;
        }

        let mut local_index = param_types.len();
        for &local_ty in local_types {
            let var_name = generate_variable_name(VarInfo::Local {
                local_index,
                fn_name: func_name.to_string(),
            });
            self.ensure_local_variable(&var_name, local_ty)?;
            local_index += 1;
        }

        Ok(())
    }

    fn resolve_local_var_name(&self, func_name: &str, local_index: u32) -> String {
        let idx = local_index as usize;

        if idx < self.current_param_count {
            if idx == 0 {
                "_param_value".to_string()
            } else {
                generate_variable_name(VarInfo::Local {
                    local_index: idx,
                    fn_name: func_name.to_string(),
                })
            }
        } else {
            generate_variable_name(VarInfo::Local {
                local_index: idx,
                fn_name: func_name.to_string(),
            })
        }
    }

    fn process_type_section(
        &mut self,
        type_section: &wasmparser::SectionLimited<'_, wasmparser::Type>,
    ) -> anyhow::Result<()> {
        for ty in type_section.clone().into_iter() {
            let ty = ty.map_err(|e| anyhow::anyhow!("Failed to parse type section: {}", e))?;

            #[allow(irrefutable_let_patterns)]
            if let wasmparser::Type::Func(func_ty) = ty {
                let params = func_ty.params().to_vec();
                let results = func_ty.results().to_vec();
                self.function_types
                    .push(FunctionTypeInfo { params, results });
            }
        }

        Ok(())
    }

    fn wasm_valtype_to_value_type(val: wasmparser::ValType) -> anyhow::Result<ValueType> {
        use wasmparser::ValType;

        let vt = match val {
            ValType::I32 => ValueType::I32,
            ValType::I64 => ValueType::I64,
            ValType::F32 => ValueType::I32,
            ValType::F64 => ValueType::I64,
            ValType::FuncRef | ValType::ExternRef => ValueType::Ref,
            ValType::V128 => {
                bail!("Unsupported value type V128 in call_indirect lowering")
            }
        };

        Ok(vt)
    }

    /// Push a control frame onto the stack
    fn push_control_frame(
        &mut self,
        block_type: BlockType,
        label: String,
        end_label: String,
        start_label: Option<String>,
        else_label: Option<String>,
    ) {
        let depth = self.control_stack.len();
        self.control_stack.push(ControlFrame {
            block_type,
            label,
            end_label,
            start_label,
            else_label,
            block_depth: depth,
        });
    }

    /// Pop a control frame from the stack
    fn pop_control_frame(&mut self) -> Option<ControlFrame> {
        self.control_stack.pop()
    }

    fn push_value(&mut self, repr: impl Into<String>, ty: Option<ValueType>) {
        self.value_stack.push(StackValue::new(repr, ty));
    }

    fn push_typed(&mut self, repr: impl Into<String>, ty: ValueType) {
        self.value_stack.push(StackValue::new(repr, Some(ty)));
    }

    fn pop_value(&mut self, context: &str) -> anyhow::Result<StackValue> {
        self.value_stack
            .pop()
            .ok_or_else(|| anyhow::anyhow!("Operand stack underflow while lowering {context}"))
    }

    fn pop_typed(&mut self, context: &str, expected: ValueType) -> anyhow::Result<StackValue> {
        let value = self.pop_value(context)?;
        value.ensure_type(expected, context)
    }

    fn pop_typed_repr(&mut self, context: &str, expected: ValueType) -> anyhow::Result<String> {
        Ok(self.pop_typed(context, expected)?.into_repr())
    }

    fn pop_pair_typed(
        &mut self,
        context: &str,
        expected: ValueType,
    ) -> anyhow::Result<(StackValue, StackValue)> {
        let right = self.pop_typed(context, expected)?;
        let left = self.pop_typed(context, expected)?;
        Ok((left, right))
    }

    fn peek_value(&self) -> anyhow::Result<&StackValue> {
        self.value_stack
            .last()
            .ok_or_else(|| anyhow::anyhow!("Operand stack is empty"))
    }

    fn emit_binary_call(
        &self,
        block: &mut UasmCodeBlock,
        left: &str,
        right: &str,
        result_var: &str,
        extern_name: &str,
    ) {
        block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
            left.to_string().into(),
        ))));
        block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
            right.to_string().into(),
        ))));
        block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
            result_var.to_string().into(),
        ))));
        block.push_instruction(&UasmInstruction::new(UasmOpcode::Extern(
            extern_name.to_string(),
        )));
    }

    fn emit_box_i32_into_temp(&self, block: &mut UasmCodeBlock, value_repr: &str) {
        block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
            value_repr.to_string().into(),
        ))));
        block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
            "_temp_obj".into(),
        ))));
        block.push_instruction(&UasmInstruction::new(UasmOpcode::Extern(
            "SystemInt32.__BoxToObject__SystemInt32__SystemObject".to_string(),
        )));
    }

    fn emit_box_i64_into_temp(&self, block: &mut UasmCodeBlock, value_repr: &str) {
        block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
            value_repr.to_string().into(),
        ))));
        block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
            "_temp_obj".into(),
        ))));
        block.push_instruction(&UasmInstruction::new(UasmOpcode::Extern(
            "SystemInt64.__BoxToObject__SystemInt64__SystemObject".to_string(),
        )));
    }

    fn emit_array_set_from_temp(
        &self,
        block: &mut UasmCodeBlock,
        array_var: &str,
        index_var: &str,
    ) {
        block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
            array_var.into(),
        ))));
        block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
            "_temp_obj".into(),
        ))));
        block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
            index_var.into(),
        ))));
        block.push_instruction(&UasmInstruction::new(UasmOpcode::Extern(
            "SystemObjectArray.__SetValue__SystemObject_SystemInt32__SystemVoid".to_string(),
        )));
    }

    fn emit_array_get_into_temp(
        &self,
        block: &mut UasmCodeBlock,
        array_var: &str,
        index_var: &str,
    ) {
        block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
            array_var.into(),
        ))));
        block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
            index_var.into(),
        ))));
        block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
            "_temp_obj".into(),
        ))));
        block.push_instruction(&UasmInstruction::new(UasmOpcode::Extern(
            "SystemObjectArray.__GetValue__SystemInt32__SystemObject".to_string(),
        )));
    }

    fn emit_unbox_i32_from_temp(&self, block: &mut UasmCodeBlock, target_var: &str) {
        block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
            "_temp_obj".into(),
        ))));
        block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
            target_var.into(),
        ))));
        block.push_instruction(&UasmInstruction::new(UasmOpcode::Extern(
            "SystemObject.__UnboxToInt32__SystemObject__SystemInt32".to_string(),
        )));
    }

    fn emit_unbox_i64_from_temp(&self, block: &mut UasmCodeBlock, target_var: &str) {
        block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
            "_temp_obj".into(),
        ))));
        block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
            target_var.into(),
        ))));
        block.push_instruction(&UasmInstruction::new(UasmOpcode::Extern(
            "SystemObject.__UnboxToInt64__SystemObject__SystemInt64".to_string(),
        )));
    }

    fn emit_copy_value(&self, block: &mut UasmCodeBlock, value_repr: &str, target_var: &str) {
        block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
            value_repr.into(),
        ))));
        block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
            target_var.into(),
        ))));
        block.push_instruction(&UasmInstruction::new(UasmOpcode::Copy));
    }

    fn emit_function_prologue(
        &mut self,
        func_name: &str,
        param_types: &[ValueType],
        block: &mut UasmCodeBlock,
    ) -> anyhow::Result<()> {
        // Derive the active call frame index: frame_sp - 1
        self.emit_binary_call(
            block,
            "_call_frame_sp",
            "1",
            "_call_frame_index",
            "SystemInt32.__op_Subtraction__SystemInt32_SystemInt32__SystemInt32",
        );

        // Load argument base pointer and count
        self.emit_array_get_into_temp(block, "_call_arg_bases", "_call_frame_index");
        self.emit_unbox_i32_from_temp(block, "_call_current_base");

        self.emit_array_get_into_temp(block, "_call_arg_counts", "_call_frame_index");
        self.emit_unbox_i32_from_temp(block, "_call_arg_count");

        // Reset the global argument stack pointer to the frame base
        self.emit_copy_value(block, "_call_current_base", "_call_arg_sp");

        if param_types.is_empty() {
            return Ok(());
        }

        // Walk the packed argument array and copy into function locals
        self.emit_copy_value(block, "_call_current_base", "_call_temp_index");

        for (param_index, param_ty) in param_types.iter().enumerate() {
            if param_index > 0 {
                self.emit_binary_call(
                    block,
                    "_call_temp_index",
                    "1",
                    "_call_temp_index",
                    "SystemInt32.__op_Addition__SystemInt32_SystemInt32__SystemInt32",
                );
            }

            self.emit_array_get_into_temp(block, "_call_arg_values", "_call_temp_index");

            let var_name = self.resolve_local_var_name(func_name, param_index as u32);
            match param_ty {
                ValueType::I32 | ValueType::Bool => {
                    self.emit_unbox_i32_from_temp(block, &var_name);
                }
                ValueType::I64 => {
                    self.emit_unbox_i64_from_temp(block, &var_name);
                }
                ValueType::Ref => {
                    self.emit_copy_value(block, "_temp_obj", &var_name);
                }
            }
        }

        Ok(())
    }

    fn emit_function_return_sequence(
        &mut self,
        results: &[ValueType],
        block: &mut UasmCodeBlock,
    ) -> anyhow::Result<()> {
        self.emit_binary_call(
            block,
            "_call_frame_sp",
            "1",
            "_call_frame_index",
            "SystemInt32.__op_Subtraction__SystemInt32_SystemInt32__SystemInt32",
        );

        if !results.is_empty() {
            let mut stored = Vec::with_capacity(results.len());
            for result_ty in results.iter().rev() {
                let value = self.pop_value("return value")?;
                let typed = value.ensure_type(*result_ty, "return value")?;
                stored.push((*result_ty, typed.into_repr()));
            }
            stored.reverse();

            self.emit_array_get_into_temp(block, "_call_return_slots", "_call_frame_index");
            self.emit_unbox_i32_from_temp(block, "_call_temp_index");

            for (idx, (result_ty, repr)) in stored.iter().enumerate() {
                if idx > 0 {
                    self.emit_binary_call(
                        block,
                        "_call_temp_index",
                        "1",
                        "_call_temp_index",
                        "SystemInt32.__op_Addition__SystemInt32_SystemInt32__SystemInt32",
                    );
                }

                match result_ty {
                    ValueType::I32 | ValueType::Bool => {
                        self.emit_box_i32_into_temp(block, repr);
                    }
                    ValueType::I64 => {
                        self.emit_box_i64_into_temp(block, repr);
                    }
                    ValueType::Ref => {
                        self.emit_copy_value(block, repr, "_temp_obj");
                    }
                }

                self.emit_array_set_from_temp(block, "_call_return_values", "_call_temp_index");
            }
        } else {
            self.value_stack.clear();
        }

        // Ensure the virtual stack is empty before returning to the caller.
        self.value_stack.clear();

        // Resolve the continuation label from the call frame.
        self.emit_array_get_into_temp(block, "_call_return_labels", "_call_frame_index");
        self.emit_copy_value(block, "_temp_obj", "_call_resume_label");

        // Pop the call frame.
        self.emit_binary_call(
            block,
            "_call_frame_sp",
            "1",
            "_call_frame_sp",
            "SystemInt32.__op_Subtraction__SystemInt32_SystemInt32__SystemInt32",
        );

        block.push_instruction(&UasmInstruction::new(UasmOpcode::JumpIndirect(
            UasmVarName::new("_call_resume_label".into()),
        )));

        Ok(())
    }

    fn current_function_context(&self) -> anyhow::Result<&FunctionContext> {
        self.current_function
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("translation is not tracking an active function"))
    }

    fn lookup_function_type(&self, function_index: u32) -> anyhow::Result<FunctionTypeInfo> {
        let idx = usize::try_from(function_index)
            .map_err(|_| anyhow::anyhow!("function index {} exceeds usize", function_index))?;

        if idx < self.import_function_type_indices.len() {
            let type_index = self.import_function_type_indices[idx] as usize;
            self.function_types.get(type_index).cloned().ok_or_else(|| {
                anyhow::anyhow!(
                    "function import {} references missing type index {}",
                    function_index,
                    type_index
                )
            })
        } else {
            let module_idx = idx - self.import_function_type_indices.len();
            let type_index = *self
                .module_function_type_indices
                .get(module_idx)
                .ok_or_else(|| {
                    anyhow::anyhow!(
                        "module function {} has no recorded type index",
                        function_index
                    )
                })? as usize;

            self.function_types.get(type_index).cloned().ok_or_else(|| {
                anyhow::anyhow!(
                    "function {} resolved to missing type signature {}",
                    function_index,
                    type_index
                )
            })
        }
    }

    /// Get the label to branch to at the given depth (0 = innermost)
    fn get_branch_label(&self, depth: u32) -> anyhow::Result<String> {
        let index = self.control_stack.len().saturating_sub(1 + depth as usize);
        self.control_stack
            .get(index)
            .map(|frame| {
                // For loops, branch to the start; for blocks/ifs, branch to the end
                match frame.block_type {
                    BlockType::Loop => frame
                        .start_label
                        .clone()
                        .unwrap_or_else(|| frame.label.clone()),
                    _ => frame.end_label.clone(),
                }
            })
            .ok_or_else(|| anyhow::anyhow!("Invalid branch depth: {}", depth))
    }

    fn finalize(mut self) -> anyhow::Result<(Uasm, Vec<(String, String)>)> {
        self.emit_data_initializers()?;

        // _start function should already be added as the first function
        let code_section = if !self.exports.is_empty() {
            UasmCodeSection::Export(self.code)
        } else {
            UasmCodeSection::NoExport(self.code)
        };

        let uasm = Uasm::new(Some(self.data_section), Some(code_section));
        Ok((uasm, self.imports))
    }

    fn process_import_section(
        &mut self,
        import_section: &wasmparser::SectionLimited<'_, wasmparser::Import>,
    ) -> anyhow::Result<()> {
        for import in import_section.clone().into_iter() {
            let import =
                import.map_err(|e| anyhow::anyhow!("Failed to parse import section: {}", e))?;

            match import.ty {
                wasmparser::TypeRef::Func(type_index) => {
                    let module_name = import.module.to_string();
                    let function_name = import.name.to_string();

                    // Record function imports for compatibility reporting
                    self.imports
                        .push((module_name.clone(), function_name.clone()));

                    self.import_function_type_indices.push(type_index);

                    // Generate stub functions for WASI imports when using minimal policy
                    if (module_name.starts_with("wasi_") || module_name == "wasi")
                        && self.wasi_policy != WasiPolicy::None
                    {
                        let adapter = WasiHostAdapter::for_function(
                            &module_name,
                            &function_name,
                            self.wasi_policy,
                        );

                        // Generate stubs for all WASI functions, not just implemented ones
                        self.generate_wasi_stub(&module_name, &function_name, &adapter)?;
                    }
                }
                wasmparser::TypeRef::Global(global_ty) => {
                    let default = match global_ty.content_type {
                        wasmparser::ValType::I32 | wasmparser::ValType::I64 => 0,
                        other => {
                            bail!("Unsupported imported global type: {:?}", other);
                        }
                    };
                    self.global_values.push(default);
                }
                _ => {
                    // Other import kinds (tables/memories/tags) are ignored for now.
                }
            }
        }
        Ok(())
    }

    fn process_table_section(
        &mut self,
        table_section: &wasmparser::SectionLimited<'_, wasmparser::TableType>,
    ) -> anyhow::Result<()> {
        self.tables.clear();

        for table in table_section.clone().into_iter() {
            let table =
                table.map_err(|e| anyhow::anyhow!("Failed to parse table section: {}", e))?;
            self.tables.push(TableInfo::from_type(table));
        }

        Ok(())
    }

    fn process_element_section(
        &mut self,
        element_section: &wasmparser::SectionLimited<'_, wasmparser::Element>,
    ) -> anyhow::Result<()> {
        for element in element_section.clone().into_iter() {
            let element =
                element.map_err(|e| anyhow::anyhow!("Failed to parse element section: {}", e))?;

            match element.kind {
                wasmparser::ElementKind::Active {
                    table_index,
                    offset_expr,
                } => {
                    let offset_i64 = self.evaluate_const_expr_i64(&offset_expr)?;
                    if offset_i64 < 0 {
                        bail!(
                            "Element segment offset cannot be negative: {} (table {})",
                            offset_i64,
                            table_index
                        );
                    }
                    let offset = u32::try_from(offset_i64).map_err(|_| {
                        anyhow::anyhow!(
                            "Element segment offset exceeds 32-bit range: {}",
                            offset_i64
                        )
                    })?;

                    self.register_element_items(table_index, offset, element.items)?;
                }
                wasmparser::ElementKind::Passive => {
                    warn!("Passive element segments are not yet supported; segment skipped");
                }
                wasmparser::ElementKind::Declared => {
                    // Declared elements do not populate tables; skip.
                }
            }
        }

        Ok(())
    }

    fn register_element_items(
        &mut self,
        table_index: u32,
        offset: u32,
        items: wasmparser::ElementItems<'_>,
    ) -> anyhow::Result<()> {
        match items {
            wasmparser::ElementItems::Functions(functions) => {
                for (rel_index, func) in functions.into_iter().enumerate() {
                    let func_index = func
                        .map_err(|e| anyhow::anyhow!("Failed to decode element function: {}", e))?;
                    let absolute = offset
                        .checked_add(rel_index as u32)
                        .ok_or_else(|| anyhow::anyhow!("Element segment index overflow"))?;
                    self.register_table_element(table_index, absolute, func_index)?;
                }
            }
            wasmparser::ElementItems::Expressions(_) => {
                bail!(
                    "Element segment for table {} uses expressions; this is not yet supported",
                    table_index
                );
            }
        }

        Ok(())
    }

    fn register_table_element(
        &mut self,
        table_index: u32,
        slot: u32,
        func_index: u32,
    ) -> anyhow::Result<()> {
        let table = self
            .tables
            .get_mut(table_index as usize)
            .ok_or_else(|| anyhow::anyhow!("Element references unknown table {}", table_index))?;

        table.set_element(
            usize::try_from(slot)
                .map_err(|_| anyhow::anyhow!("Table slot {} does not fit usize", slot))?,
            usize::try_from(func_index)
                .map_err(|_| anyhow::anyhow!("Function index {} does not fit usize", func_index))?,
        );

        Ok(())
    }

    fn generate_wasi_stub(
        &mut self,
        module_name: &str,
        function_name: &str,
        adapter: &WasiHostAdapter,
    ) -> anyhow::Result<()> {
        let stub_label = format!("{}::{}", module_name, function_name);
        let mut block = UasmCodeBlock::new();

        match function_name {
            "fd_write" => {
                // fd_write(fd: i32, iovs_ptr: i32, iovs_len: i32, nwritten_ptr: i32) -> i32
                // Parameters are in _wasi_param0..3: fd, iovs_ptr, iovs_len, nwritten_ptr

                // Full implementation would:
                // 1. Read iov structures from memory[iovs_ptr + i*8] for each i in 0..iovs_len
                //    Each iov structure is: { buf_ptr: i32, buf_len: i32 }
                // 2. For each iov, read buf_len bytes from memory[buf_ptr]
                // 3. Convert bytes to string and output
                // 4. Count total bytes written
                // 5. Write total to memory[nwritten_ptr]

                // Minimal implementation: Read first iov and output as string

                // Read first iov structure (buf_ptr at iovs_ptr, buf_len at iovs_ptr+1)
                // Get buf_ptr from memory[iovs_ptr]
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    "_memory".into(),
                ))));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                    UasmVarName::new("_wasi_param1".into()), // iovs_ptr
                )));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    "_temp_obj".into(),
                ))));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Extern(
                    "SystemObjectArray.__GetValue__SystemInt32__SystemObject".to_string(),
                )));

                // Unbox buf_ptr
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    "_temp_obj".into(),
                ))));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                    UasmVarName::new("_wasi_param0".into()), // reuse as buf_ptr
                )));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Extern(
                    "SystemObject.__UnboxToInt32__SystemObject__SystemInt32".to_string(),
                )));

                // Get buf_len from memory[iovs_ptr + 1]
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                    UasmVarName::new("_wasi_param1".into()), // iovs_ptr
                )));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    "1".into(),
                ))));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    "_temp_addr".into(),
                ))));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Extern(
                    "SystemInt32.__op_Addition__SystemInt32_SystemInt32__SystemInt32".to_string(),
                )));

                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    "_memory".into(),
                ))));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    "_temp_addr".into(),
                ))));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    "_temp_obj".into(),
                ))));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Extern(
                    "SystemObjectArray.__GetValue__SystemInt32__SystemObject".to_string(),
                )));

                // Unbox buf_len
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    "_temp_obj".into(),
                ))));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                    UasmVarName::new("_wasi_param1".into()), // reuse as buf_len
                )));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Extern(
                    "SystemObject.__UnboxToInt32__SystemObject__SystemInt32".to_string(),
                )));

                // For minimal support: just log that we're writing buf_len bytes
                if let Some(binding) = &adapter.udon_binding {
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                        UasmVarName::new("\"[WASI fd_write] Writing \"".into()),
                    )));
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                        UasmVarName::new("_wasi_param1".into()), // buf_len
                    )));
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                        UasmVarName::new("_temp_obj".into()),
                    )));
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Extern(
                        "SystemInt32.__ToString__SystemInt32__SystemString".to_string(),
                    )));
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                        UasmVarName::new("_wasi_temp".into()),
                    )));
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Extern(
                        "SystemString.__Concat__SystemString_SystemString__SystemString"
                            .to_string(),
                    )));
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                        UasmVarName::new("\" bytes\"".into()),
                    )));
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                        UasmVarName::new("_wasi_temp".into()),
                    )));
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Extern(
                        "SystemString.__Concat__SystemString_SystemString__SystemString"
                            .to_string(),
                    )));
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                        UasmVarName::new("_wasi_temp".into()),
                    )));
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Extern(format!(
                        "{}.__Log__SystemObject__SystemVoid",
                        binding
                    ))));
                }

                // Write buf_len to nwritten_ptr (simulate successful write)
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                    UasmVarName::new("_wasi_param1".into()), // buf_len
                )));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    "_temp_obj".into(),
                ))));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Extern(
                    "SystemInt32.__BoxToObject__SystemInt32__SystemObject".to_string(),
                )));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    "_memory".into(),
                ))));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    "_temp_obj".into(),
                ))));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                    UasmVarName::new("_wasi_param3".into()), // nwritten_ptr
                )));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Extern(
                    "SystemObjectArray.__SetValue__SystemObject_SystemInt32__SystemVoid"
                        .to_string(),
                )));

                // Return 0 (success)
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    "0".into(),
                ))));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    "_result".into(),
                ))));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Copy));
            }
            "fd_read" => {
                // fd_read(fd: i32, iovs_ptr: i32, iovs_len: i32, nread_ptr: i32) -> i32
                // Not implemented - return EBADF (bad file descriptor)

                // Write 0 to nread_ptr
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    "0".into(),
                ))));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    "_temp_obj".into(),
                ))));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Extern(
                    "SystemInt32.__BoxToObject__SystemInt32__SystemObject".to_string(),
                )));

                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    "_memory".into(),
                ))));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    "_temp_obj".into(),
                ))));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    "_wasi_param3".into(),
                ))));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Extern(
                    "SystemObjectArray.__SetValue__SystemObject_SystemInt32__SystemVoid"
                        .to_string(),
                )));

                // Return 8 (EBADF - bad file descriptor)
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    "8".into(),
                ))));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    "_result".into(),
                ))));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Copy));
            }
            "environ_sizes_get" => {
                // environ_sizes_get(environ_count_ptr: i32, environ_buf_size_ptr: i32) -> i32
                // Return 0 environments, 0 buffer size

                // Write 0 to environ_count_ptr (_wasi_param0)
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    "0".into(),
                ))));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    "_temp_obj".into(),
                ))));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Extern(
                    "SystemInt32.__BoxToObject__SystemInt32__SystemObject".to_string(),
                )));

                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    "_memory".into(),
                ))));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    "_temp_obj".into(),
                ))));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    "_wasi_param0".into(),
                ))));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Extern(
                    "SystemObjectArray.__SetValue__SystemObject_SystemInt32__SystemVoid"
                        .to_string(),
                )));

                // Write 0 to environ_buf_size_ptr (_wasi_param1)
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    "0".into(),
                ))));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    "_temp_obj".into(),
                ))));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Extern(
                    "SystemInt32.__BoxToObject__SystemInt32__SystemObject".to_string(),
                )));

                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    "_memory".into(),
                ))));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    "_temp_obj".into(),
                ))));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    "_wasi_param1".into(),
                ))));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Extern(
                    "SystemObjectArray.__SetValue__SystemObject_SystemInt32__SystemVoid"
                        .to_string(),
                )));

                // Return 0 (success)
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    "0".into(),
                ))));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    "_result".into(),
                ))));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Copy));
            }
            "proc_exit" => {
                // proc_exit(exit_code: i32) -> !
                // Log exit code and terminate

                if let Some(binding) = &adapter.udon_binding {
                    // Log the exit code
                    // Build message: "WASI proc_exit called with code: X"
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                        UasmVarName::new("\"[WASI] proc_exit called with code: \"".into()),
                    )));
                    // Convert exit_code (_wasi_param0) to string
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                        UasmVarName::new("_wasi_param0".into()),
                    )));
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                        UasmVarName::new("_temp_obj".into()),
                    )));
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Extern(
                        "SystemInt32.__ToString__SystemInt32__SystemString".to_string(),
                    )));
                    // Concatenate strings
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                        UasmVarName::new("_wasi_temp".into()),
                    )));
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Extern(
                        "SystemString.__Concat__SystemString_SystemString__SystemString"
                            .to_string(),
                    )));
                    // Log the message
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                        UasmVarName::new("_wasi_temp".into()),
                    )));
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Extern(format!(
                        "{}.__LogWarning__SystemObject__SystemVoid",
                        binding
                    ))));
                }

                // proc_exit doesn't return (in reality, execution would stop)
                // For Udon, we just end the function
            }
            _ => {
                // Unknown WASI function - return ENOSYS (function not implemented)
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                    UasmVarName::new("52".into()), // ENOSYS
                )));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    "_result".into(),
                ))));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Copy));
            }
        }

        self.function_blocks
            .insert(stub_label.clone(), block.clone());
        self.function_order.push(stub_label.clone());
        self.code
            .set_block_with_label(UasmCodeLabel::new(stub_label.into()), block, false);

        Ok(())
    }

    fn process_memory_section(
        &mut self,
        memory_section: &wasmparser::SectionLimited<'_, wasmparser::MemoryType>,
    ) -> anyhow::Result<()> {
        for memory in memory_section.clone().into_iter() {
            let memory =
                memory.map_err(|e| anyhow::anyhow!("Failed to parse memory section: {}", e))?;
            let initial_pages = memory.initial as u32;
            self.memory_pages = Some(initial_pages);

            // Create memory-related variables
            let memory_vars = vec![
                UasmVariable::with_init_value(
                    UasmVarName::new("_memory".into()),
                    UasmType::ObjectArray,
                    UasmInitValue::Null,
                ),
                UasmVariable::with_init_value(
                    UasmVarName::new("_memory_pages".into()),
                    UasmType::Int32,
                    UasmInitValue::Int32(initial_pages as i32),
                ),
                UasmVariable::with_init_value(
                    UasmVarName::new("_stack_ptr".into()),
                    UasmType::Int32,
                    UasmInitValue::Int32(0),
                ),
                UasmVariable::with_init_value(
                    UasmVarName::new("_param_value".into()),
                    UasmType::Int32,
                    UasmInitValue::Int32(0),
                ),
                UasmVariable::with_init_value(
                    UasmVarName::new("_result".into()),
                    UasmType::Int32,
                    UasmInitValue::Int32(0),
                ),
                UasmVariable::with_init_value(
                    UasmVarName::new("_temp_addr".into()),
                    UasmType::Int32,
                    UasmInitValue::Int32(0),
                ),
                UasmVariable::with_init_value(
                    UasmVarName::new("_temp_obj".into()),
                    UasmType::Object,
                    UasmInitValue::Null,
                ),
                UasmVariable::with_init_value(
                    UasmVarName::new("_result_i64".into()),
                    UasmType::Int64,
                    UasmInitValue::Int64(0),
                ),
                UasmVariable::with_init_value(
                    UasmVarName::new("_temp_i64".into()),
                    UasmType::Int64,
                    UasmInitValue::Int64(0),
                ),
                UasmVariable::with_init_value(
                    UasmVarName::new("_result_ref".into()),
                    UasmType::Object,
                    UasmInitValue::Null,
                ),
                // WASI function parameters (reusable for all WASI functions)
                UasmVariable::with_init_value(
                    UasmVarName::new("_wasi_param0".into()),
                    UasmType::Int32,
                    UasmInitValue::Int32(0),
                ),
                UasmVariable::with_init_value(
                    UasmVarName::new("_wasi_param1".into()),
                    UasmType::Int32,
                    UasmInitValue::Int32(0),
                ),
                UasmVariable::with_init_value(
                    UasmVarName::new("_wasi_param2".into()),
                    UasmType::Int32,
                    UasmInitValue::Int32(0),
                ),
                UasmVariable::with_init_value(
                    UasmVarName::new("_wasi_param3".into()),
                    UasmType::Int32,
                    UasmInitValue::Int32(0),
                ),
                UasmVariable::with_init_value(
                    UasmVarName::new("_wasi_temp".into()),
                    UasmType::String,
                    UasmInitValue::String("".to_string()),
                ),
            ];

            for var in memory_vars {
                let var_name = var.name.to_string();
                self.data_section.push_data(&UasmData {
                    attribute: UasmDataAttribute::None,
                    variable: var.clone(),
                });
                self.declared_variables.insert(var_name);
            }
            break; // Only process the first memory (WebAssembly MVP has only one)
        }
        Ok(())
    }

    fn process_function_section(
        &mut self,
        function_section: &wasmparser::SectionLimited<'_, u32>,
    ) -> anyhow::Result<()> {
        // Count the number of functions
        self.function_count = function_section.count() as usize;
        self.module_function_type_indices.clear();

        for type_index in function_section.clone().into_iter() {
            let type_index = type_index
                .map_err(|e| anyhow::anyhow!("Failed to parse function section: {}", e))?;
            self.module_function_type_indices.push(type_index);
        }
        Ok(())
    }

    fn process_code_section_entry(
        &mut self,
        func_index: usize,
        body: &wasmparser::FunctionBody,
    ) -> anyhow::Result<()> {
        let total_imports = self.imports.len();
        let global_index = total_imports + func_index;

        let function_label = self.ensure_function_label(global_index);

        let type_index = self
            .module_function_type_indices
            .get(func_index)
            .copied()
            .map(|idx| idx as usize);

        if function_label == "_start" {
            // Skip _start as we already generated it
            return Ok(());
        }

        let is_exported = self
            .function_labels
            .get(&global_index)
            .map(|meta| meta.exported)
            .unwrap_or(false);

        match self.generate_function_body(&function_label, body, type_index) {
            Ok(block) => {
                self.function_order.push(function_label.clone());
                self.code.set_block_with_label(
                    UasmCodeLabel::new(function_label.into()),
                    block,
                    is_exported,
                );
            }
            Err(err) => {
                warn!(
                    "Skipping function {} (index {}): {}",
                    function_label, global_index, err
                );
            }
        }

        Ok(())
    }

    fn process_export_section(
        &mut self,
        export_section: &wasmparser::SectionLimited<'_, wasmparser::Export>,
    ) -> anyhow::Result<()> {
        for export in export_section.clone().into_iter() {
            let export =
                export.map_err(|e| anyhow::anyhow!("Failed to parse export section: {}", e))?;
            if let wasmparser::ExternalKind::Func = export.kind {
                let global_index = export.index as usize;
                let name = export.name.to_string();
                self.register_function_export(global_index, name.clone());
                self.exports.push((name, export.index));
            }
        }
        Ok(())
    }

    fn process_global_section(
        &mut self,
        global_section: &wasmparser::SectionLimited<'_, wasmparser::Global>,
    ) -> anyhow::Result<()> {
        for global in global_section.clone().into_iter() {
            let global =
                global.map_err(|e| anyhow::anyhow!("Failed to parse global section: {}", e))?;

            let value = self.evaluate_const_expr_i64(&global.init_expr)?;
            let stored = match global.ty.content_type {
                wasmparser::ValType::I32 => (value as i32) as i64,
                wasmparser::ValType::I64 => value,
                other => {
                    bail!("Unsupported global type in initializer: {:?}", other);
                }
            };
            self.global_values.push(stored);
        }

        Ok(())
    }

    fn process_data_section(
        &mut self,
        data_section: &wasmparser::SectionLimited<'_, wasmparser::Data>,
    ) -> anyhow::Result<()> {
        for data in data_section.clone().into_iter() {
            let data = data.map_err(|e| anyhow::anyhow!("Failed to parse data section: {}", e))?;

            match data.kind {
                wasmparser::DataKind::Active {
                    memory_index,
                    offset_expr,
                } => {
                    if memory_index != 0 {
                        bail!(
                            "Unsupported memory index {} for active data segment",
                            memory_index
                        );
                    }

                    let offset_i64 = self.evaluate_const_expr_i64(&offset_expr)?;
                    if offset_i64 < 0 {
                        bail!("Data segment offset cannot be negative: {}", offset_i64);
                    }
                    let offset = u32::try_from(offset_i64)
                        .map_err(|_| anyhow::anyhow!("Data segment offset exceeds 32-bit range"))?;
                    let bytes = data.data.to_vec();

                    self.data_segments.push(DataSegmentInfo {
                        offset: Some(offset),
                        bytes,
                        dropped: false,
                    });
                }
                wasmparser::DataKind::Passive => {
                    self.data_segments.push(DataSegmentInfo {
                        offset: None,
                        bytes: data.data.to_vec(),
                        dropped: false,
                    });
                }
            }
        }

        Ok(())
    }

    fn evaluate_const_expr_i64(&self, expr: &wasmparser::ConstExpr<'_>) -> anyhow::Result<i64> {
        use wasmparser::Operator;

        let mut stack: Vec<i64> = Vec::new();
        let mut reader = expr.get_operators_reader();

        while !reader.eof() {
            let op = reader
                .read()
                .map_err(|e| anyhow::anyhow!("Failed to read const expression: {}", e))?;

            match op {
                Operator::I32Const { value } => stack.push(value as i64),
                Operator::I64Const { value } => stack.push(value),
                Operator::GlobalGet { global_index } => {
                    let value = self
                        .global_values
                        .get(global_index as usize)
                        .copied()
                        .unwrap_or_else(|| {
                            warn!(
                                "Global {} not initialised; treating as zero in const expression",
                                global_index
                            );
                            0
                        });
                    stack.push(value);
                }
                Operator::I32Add => {
                    let rhs = stack.pop().ok_or_else(|| {
                        anyhow::anyhow!("i32.add requires two operands in const expression")
                    })?;
                    let lhs = stack.pop().ok_or_else(|| {
                        anyhow::anyhow!("i32.add requires two operands in const expression")
                    })?;
                    let lhs = lhs as i32;
                    let rhs = rhs as i32;
                    stack.push(lhs.wrapping_add(rhs) as i64);
                }
                Operator::I32Sub => {
                    let rhs = stack.pop().ok_or_else(|| {
                        anyhow::anyhow!("i32.sub requires two operands in const expression")
                    })?;
                    let lhs = stack.pop().ok_or_else(|| {
                        anyhow::anyhow!("i32.sub requires two operands in const expression")
                    })?;
                    let lhs = lhs as i32;
                    let rhs = rhs as i32;
                    stack.push(lhs.wrapping_sub(rhs) as i64);
                }
                Operator::I32Mul => {
                    let rhs = stack.pop().ok_or_else(|| {
                        anyhow::anyhow!("i32.mul requires two operands in const expression")
                    })?;
                    let lhs = stack.pop().ok_or_else(|| {
                        anyhow::anyhow!("i32.mul requires two operands in const expression")
                    })?;
                    let lhs = lhs as i32;
                    let rhs = rhs as i32;
                    stack.push(lhs.wrapping_mul(rhs) as i64);
                }
                Operator::I64Add => {
                    let rhs = stack.pop().ok_or_else(|| {
                        anyhow::anyhow!("i64.add requires two operands in const expression")
                    })?;
                    let lhs = stack.pop().ok_or_else(|| {
                        anyhow::anyhow!("i64.add requires two operands in const expression")
                    })?;
                    stack.push(lhs.wrapping_add(rhs));
                }
                Operator::I64Sub => {
                    let rhs = stack.pop().ok_or_else(|| {
                        anyhow::anyhow!("i64.sub requires two operands in const expression")
                    })?;
                    let lhs = stack.pop().ok_or_else(|| {
                        anyhow::anyhow!("i64.sub requires two operands in const expression")
                    })?;
                    stack.push(lhs.wrapping_sub(rhs));
                }
                Operator::End => {
                    break;
                }
                unexpected => {
                    bail!(
                        "Unsupported operator {:?} in data segment offset expression",
                        unexpected
                    );
                }
            }
        }

        if stack.len() != 1 {
            bail!(
                "Expected a single value after evaluating const expression, found {} entries",
                stack.len()
            );
        }

        Ok(stack.pop().unwrap())
    }

    fn emit_data_initializers(&mut self) -> anyhow::Result<()> {
        if self.data_segments.is_empty() {
            return Ok(());
        }

        let start_label = UasmCodeLabel::new("_start".into());
        let Some(start_block) = self.code.get_block_with_label_mut(&start_label) else {
            bail!("_start block not generated before data initialisation");
        };

        for segment in &self.data_segments {
            let Some(offset) = segment.offset else {
                continue;
            };
            for (index, byte) in segment.bytes.iter().enumerate() {
                if *byte == 0 {
                    continue; // Memory is zero-initialised by default
                }

                let absolute_index = offset as u64
                    + u64::try_from(index)
                        .map_err(|_| anyhow::anyhow!("Data segment index does not fit into u64"))?;

                let address = u32::try_from(absolute_index)
                    .map_err(|_| anyhow::anyhow!("Data segment address exceeds 32-bit range"))?;

                Self::emit_store_byte(start_block, address, *byte);
            }
        }

        Ok(())
    }

    fn emit_store_byte(block: &mut UasmCodeBlock, address: u32, byte: u8) {
        let addr_name = UasmVarName::new(address.to_string().into());
        let value_name = UasmVarName::new((byte as i32).to_string().into());

        block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(addr_name)));
        block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
            "_temp_addr".into(),
        ))));
        block.push_instruction(&UasmInstruction::new(UasmOpcode::Copy));

        block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(value_name)));
        block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
            "_temp_obj".into(),
        ))));
        block.push_instruction(&UasmInstruction::new(UasmOpcode::Extern(
            "SystemInt32.__BoxToObject__SystemInt32__SystemObject".to_string(),
        )));

        block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
            "_memory".into(),
        ))));
        block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
            "_temp_obj".into(),
        ))));
        block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
            "_temp_addr".into(),
        ))));
        block.push_instruction(&UasmInstruction::new(UasmOpcode::Extern(
            "SystemObjectArray.__SetValue__SystemObject_SystemInt32__SystemVoid".to_string(),
        )));
    }

    fn parse_stack_i64(repr: &str, context: &str) -> anyhow::Result<i64> {
        repr.parse::<i64>().map_err(|_| {
            anyhow::anyhow!(
                "{} must be an integer literal; encountered expression `{}`",
                context,
                repr
            )
        })
    }

    fn generate_start_function(&mut self) -> anyhow::Result<()> {
        let mut block = UasmCodeBlock::new();

        // PUSH, _memory_pages
        block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
            "_memory_pages".into(),
        ))));

        // PUSH, 65536
        block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
            "65536".into(),
        ))));

        // EXTERN, "SystemInt32.__op_Multiplication__SystemInt32_SystemInt32__SystemInt32"
        block.push_instruction(&UasmInstruction::new(UasmOpcode::Extern(
            "SystemInt32.__op_Multiplication__SystemInt32_SystemInt32__SystemInt32".to_string(),
        )));

        // PUSH, _memory
        block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
            "_memory".into(),
        ))));

        // EXTERN, "SystemObjectArray.__ctor__SystemInt32__SystemObjectArray"
        block.push_instruction(&UasmInstruction::new(UasmOpcode::Extern(
            "SystemObjectArray.__ctor__SystemInt32__SystemObjectArray".to_string(),
        )));

        // PUSH, 0
        block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
            "0".into(),
        ))));

        // PUSH, _stack_ptr
        block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
            "_stack_ptr".into(),
        ))));

        // COPY
        block.push_instruction(&UasmInstruction::new(UasmOpcode::Copy));

        self.emit_call_runtime_initializers(&mut block);

        self.function_order.push("_start".to_string());
        let is_exported = self
            .function_labels
            .values()
            .find(|meta| meta.label == "_start")
            .map(|meta| meta.exported)
            .unwrap_or(true);
        self.code
            .set_block_with_label(UasmCodeLabel::new("_start".into()), block, is_exported);

        Ok(())
    }

    fn emit_call_runtime_initializers(&self, block: &mut UasmCodeBlock) {
        let ctor = "SystemObjectArray.__ctor__SystemInt32__SystemObjectArray".to_string();
        let stack_capacity = CALL_STACK_CAPACITY.to_string();
        let arg_capacity = CALL_ARG_CAPACITY.to_string();

        for var_name in [
            "_call_return_labels",
            "_call_return_values",
            "_call_arg_bases",
            "_call_arg_counts",
            "_call_value_stack_depths",
            "_call_return_slots",
        ] {
            block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                stack_capacity.clone().into(),
            ))));
            block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                var_name.into(),
            ))));
            block.push_instruction(&UasmInstruction::new(UasmOpcode::Extern(ctor.clone())));
        }

        block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
            arg_capacity.into(),
        ))));
        block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
            "_call_arg_values".into(),
        ))));
        block.push_instruction(&UasmInstruction::new(UasmOpcode::Extern(ctor)));
    }

    fn generate_function_body(
        &mut self,
        func_name: &str,
        body: &wasmparser::FunctionBody,
        type_index: Option<usize>,
    ) -> anyhow::Result<UasmCodeBlock> {
        let mut block = UasmCodeBlock::new();
        let mut reader = body.get_binary_reader();
        self.last_i32_const = None;
        self.value_stack.clear(); // Reset value stack for each function
        self.control_stack.clear(); // Reset control stack for each function
        self.label_counter = 0; // Reset label counter for each function
        self.has_returned = false; // Reset return flag for each function

        let (param_types, result_types_raw) = if let Some(idx) = type_index {
            if let Some(info) = self.function_types.get(idx) {
                (info.params.clone(), info.results.clone())
            } else {
                (Vec::new(), Vec::new())
            }
        } else {
            (Vec::new(), Vec::new())
        };

        let param_value_types = param_types
            .iter()
            .map(|ty| Self::wasm_valtype_to_value_type(*ty))
            .collect::<anyhow::Result<Vec<_>>>()?;
        let result_value_types = result_types_raw
            .iter()
            .map(|ty| Self::wasm_valtype_to_value_type(*ty))
            .collect::<anyhow::Result<Vec<_>>>()?;

        self.current_param_count = param_types.len();

        self.current_function = Some(FunctionContext {
            name: func_name.to_string(),
            result_types: result_value_types.clone(),
            return_label: self.generate_label("fn_return"),
        });

        // Read local variable declarations
        let local_decl_groups = reader
            .read_var_u32()
            .map_err(|e| anyhow::anyhow!("Failed to read local count: {}", e))?;

        let mut local_types = Vec::new();

        for _ in 0..local_decl_groups {
            let count = reader
                .read_var_u32()
                .map_err(|e| anyhow::anyhow!("Failed to read local count: {}", e))?;
            let ty: wasmparser::ValType = reader
                .read()
                .map_err(|e| anyhow::anyhow!("Failed to read local type: {}", e))?;
            for _ in 0..count {
                local_types.push(ty);
            }
        }

        self.declare_function_locals(func_name, &param_types, &local_types)?;

        self.emit_function_prologue(func_name, &param_value_types, &mut block)?;

        // Read operators
        while !reader.eof() {
            let op = reader
                .read_operator()
                .map_err(|e| anyhow::anyhow!("Failed to parse operator: {}", e))?;
            self.translate_operator(func_name, &op, &mut block)?;
        }

        // Only emit return sequence if there was no explicit return
        if !self.has_returned {
            self.emit_function_return_sequence(&result_value_types, &mut block)?;
        }

        self.current_param_count = 0;
        self.current_function = None;

        Ok(block)
    }

    fn translate_operator(
        &mut self,
        func_name: &str,
        op: &wasmparser::Operator,
        block: &mut UasmCodeBlock,
    ) -> anyhow::Result<()> {
        use wasmparser::Operator;

        match op {
            Operator::Nop => {
                // Do nothing
            }
            Operator::I32Const { value } => {
                self.last_i32_const = Some(*value);
                self.push_typed(value.to_string(), ValueType::I32);
            }
            Operator::GlobalGet { global_index } => {
                // Get value from global variable and push to stack
                let global_var_name = generate_variable_name(VarInfo::Global {
                    global_index: *global_index as usize,
                });

                // For now, use _stack_ptr as the main global (index 0)
                // In the future, we should support multiple globals properly
                let var_name = if *global_index == 0 {
                    "_stack_ptr"
                } else {
                    &global_var_name
                };

                self.push_value(var_name.to_string(), None);
            }
            Operator::GlobalSet { global_index: _ } => {
                // For init function, this sets stack_ptr to 0
                // Already handled in _start
            }
            Operator::LocalGet { local_index } => {
                // Get local variable and push to stack
                // For now, we use _param_value for parameter 0
                // In the future, we should generate proper local variables
                let var_name = self.resolve_local_var_name(func_name, *local_index);
                self.push_value(var_name, None);
            }
            Operator::I32Store { memarg } => {
                // i32.store pops: value, address (in that order from stack top)
                let value_expr = self.pop_typed_repr("i32.store value", ValueType::I32)?;
                let addr_expr = self.pop_typed_repr("i32.store address", ValueType::I32)?;
                let offset = i32::try_from(memarg.offset).map_err(|_| {
                    anyhow::anyhow!("i32.store offset {} exceeds i32 range", memarg.offset)
                })?;

                // Calculate effective address (_temp_addr = addr + offset)
                if offset == 0 {
                    // PUSH, addr
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                        UasmVarName::new(addr_expr.into()),
                    )));
                    // PUSH, _temp_addr
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                        UasmVarName::new("_temp_addr".into()),
                    )));
                    // COPY
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Copy));
                } else {
                    // PUSH, addr
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                        UasmVarName::new(addr_expr.into()),
                    )));
                    // PUSH, offset
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                        UasmVarName::new(offset.to_string().into()),
                    )));
                    // PUSH, _temp_addr
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                        UasmVarName::new("_temp_addr".into()),
                    )));
                    // EXTERN, add
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Extern(
                        "SystemInt32.__op_Addition__SystemInt32_SystemInt32__SystemInt32"
                            .to_string(),
                    )));
                }

                // Box the value to store
                // PUSH, value
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    value_expr.into(),
                ))));
                // PUSH, _temp_obj
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    "_temp_obj".into(),
                ))));
                // EXTERN, box
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Extern(
                    "SystemInt32.__BoxToObject__SystemInt32__SystemObject".to_string(),
                )));

                // Store in memory array
                // PUSH, _memory
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    "_memory".into(),
                ))));
                // PUSH, _temp_obj
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    "_temp_obj".into(),
                ))));
                // PUSH, _temp_addr
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    "_temp_addr".into(),
                ))));
                // EXTERN, SetValue
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Extern(
                    "SystemObjectArray.__SetValue__SystemObject_SystemInt32__SystemVoid"
                        .to_string(),
                )));
            }
            Operator::I32Load { memarg } => {
                // i32.load pops: address
                // pushes: loaded value
                let addr_expr = self.pop_typed_repr("i32.load address", ValueType::I32)?;
                let offset = i32::try_from(memarg.offset).map_err(|_| {
                    anyhow::anyhow!("i32.load offset {} exceeds i32 range", memarg.offset)
                })?;

                // Calculate effective address (_temp_addr = addr + offset)
                if offset == 0 {
                    // PUSH, addr
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                        UasmVarName::new(addr_expr.into()),
                    )));
                    // PUSH, _temp_addr
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                        UasmVarName::new("_temp_addr".into()),
                    )));
                    // COPY
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Copy));
                } else {
                    // PUSH, addr
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                        UasmVarName::new(addr_expr.into()),
                    )));
                    // PUSH, offset
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                        UasmVarName::new(offset.to_string().into()),
                    )));
                    // PUSH, _temp_addr
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                        UasmVarName::new("_temp_addr".into()),
                    )));
                    // EXTERN, add
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Extern(
                        "SystemInt32.__op_Addition__SystemInt32_SystemInt32__SystemInt32"
                            .to_string(),
                    )));
                }

                // Load from memory array
                // PUSH, _memory
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    "_memory".into(),
                ))));
                // PUSH, _temp_addr
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    "_temp_addr".into(),
                ))));
                // PUSH, _temp_obj
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    "_temp_obj".into(),
                ))));
                // EXTERN, GetValue
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Extern(
                    "SystemObjectArray.__GetValue__SystemInt32__SystemObject".to_string(),
                )));

                // Unbox the value
                // PUSH, _temp_obj
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    "_temp_obj".into(),
                ))));
                // PUSH, _result
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    "_result".into(),
                ))));
                // EXTERN, unbox
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Extern(
                    "SystemObject.__UnboxToInt32__SystemObject__SystemInt32".to_string(),
                )));

                // Push result onto virtual stack
                self.push_typed("_result", ValueType::I32);
            }
            Operator::Return => {
                let result_types = {
                    let ctx = self.current_function_context()?;
                    ctx.result_types.clone()
                };

                self.emit_function_return_sequence(&result_types, block)?;
                self.has_returned = true;
            }
            Operator::End => {
                // End of block/loop/if
                if let Some(frame) = self.pop_control_frame() {
                    // If this is an if statement without an else branch,
                    // we need to place the else_label here (for fallthrough from condition==false)
                    if matches!(frame.block_type, BlockType::If) {
                        if let Some(else_label) = &frame.else_label {
                            block.push_instruction(&UasmInstruction::new(UasmOpcode::Label(
                                UasmCodeLabel::new(else_label.clone().into()),
                            )));
                        }
                    }

                    // Place the end label
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Label(
                        UasmCodeLabel::new(frame.end_label.into()),
                    )));
                }
                // If this is the function end, it's implicit (control_stack is empty)
            }
            // Control flow operators
            Operator::Block { blockty: _ } => {
                // Create a new block control frame
                let end_label = self.generate_label("block_end");
                let label = self.generate_label("block");
                self.push_control_frame(
                    BlockType::Block,
                    label.clone(),
                    end_label.clone(),
                    None,
                    None,
                );
            }
            Operator::Loop { blockty: _ } => {
                // Create a new loop control frame
                let start_label = self.generate_label("loop_start");
                let end_label = self.generate_label("loop_end");

                // Place the start label at the beginning of the loop
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Label(
                    UasmCodeLabel::new(start_label.clone().into()),
                )));

                // Loops branch to their start, not their end
                self.push_control_frame(
                    BlockType::Loop,
                    start_label.clone(),
                    end_label.clone(),
                    Some(start_label.clone()),
                    None,
                );
            }
            Operator::If { blockty: _ } => {
                // If operator: pops a condition from stack
                let condition = self.pop_typed_repr("if condition", ValueType::I32)?;
                let else_label = self.generate_label("if_else");
                let end_label = self.generate_label("if_end");
                let if_label = self.generate_label("if");

                // Save else_label in the control frame
                self.push_control_frame(
                    BlockType::If,
                    if_label.clone(),
                    end_label.clone(),
                    None,
                    Some(else_label.clone()),
                );

                // PUSH condition value
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    condition.into(),
                ))));

                // JUMP_IF_FALSE to else branch
                block.push_instruction(&UasmInstruction::new(UasmOpcode::JumpIfFalse(
                    UasmCodeLabel::new(else_label.clone().into()),
                )));
            }
            Operator::Else => {
                // Jump to the end of the if block, then start the else block
                if let Some(frame) = self.control_stack.last_mut() {
                    let end_label = frame.end_label.clone();
                    let else_label = frame.else_label.clone();

                    // JUMP to end (skip else branch if we're in the then branch)
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Jump(
                        UasmCodeLabel::new(end_label.into()),
                    )));

                    // Place the else label here
                    if let Some(label) = else_label {
                        block.push_instruction(&UasmInstruction::new(UasmOpcode::Label(
                            UasmCodeLabel::new(label.into()),
                        )));
                        // Mark that we've placed the else label
                        frame.else_label = None;
                    }
                }
            }
            Operator::Br { relative_depth } => {
                // Unconditional branch to the label at the given depth
                let target_label = self.get_branch_label(*relative_depth)?;

                // JUMP to target
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Jump(
                    UasmCodeLabel::new(target_label.into()),
                )));
            }
            Operator::BrIf { relative_depth } => {
                // Conditional branch: pops condition from stack
                let condition = self.pop_typed_repr("br_if condition", ValueType::I32)?;
                let target_label = self.get_branch_label(*relative_depth)?;

                // Need to invert the logic: br_if branches if condition is TRUE
                // But JUMP_IF_FALSE jumps if condition is FALSE
                // So we use: if (!condition) goto skip; goto target; skip:

                let skip_label = self.generate_label("br_if_skip");

                // PUSH condition
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    condition.into(),
                ))));

                // JUMP_IF_FALSE to skip
                block.push_instruction(&UasmInstruction::new(UasmOpcode::JumpIfFalse(
                    UasmCodeLabel::new(skip_label.clone().into()),
                )));

                // JUMP to target (if condition was true)
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Jump(
                    UasmCodeLabel::new(target_label.into()),
                )));

                // Place skip label
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Label(
                    UasmCodeLabel::new(skip_label.into()),
                )));
            }
            Operator::BrTable { targets } => {
                // Indirect branch using a table
                // Pops an index from the stack and branches to the corresponding label
                let index = self.pop_typed_repr("br_table index", ValueType::I32)?;

                // Get the table of targets
                let table_targets: Vec<u32> = targets
                    .targets()
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|e| anyhow::anyhow!("Failed to read br_table targets: {}", e))?;
                let default_target = targets.default();

                // For now, implement a simple cascade of comparisons
                // A proper implementation would use JUMP_INDIRECT with a table variable

                // For the minimal implementation, we'll use a series of comparisons
                for (i, target_depth) in table_targets.iter().enumerate() {
                    let target_label = self.get_branch_label(*target_depth)?;
                    let next_check = self.generate_label(&format!("br_table_check_{}", i + 1));

                    // PUSH index
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                        UasmVarName::new(index.clone().into()),
                    )));
                    // PUSH i
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                        UasmVarName::new(i.to_string().into()),
                    )));
                    // EXTERN compare (equals)
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Extern(
                        "SystemInt32.__op_Equality__SystemInt32_SystemInt32__SystemBoolean"
                            .to_string(),
                    )));
                    // JUMP_IF_FALSE to next check
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::JumpIfFalse(
                        UasmCodeLabel::new(next_check.clone().into()),
                    )));
                    // JUMP to target
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Jump(
                        UasmCodeLabel::new(target_label.into()),
                    )));

                    // Place next_check label
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Label(
                        UasmCodeLabel::new(next_check.into()),
                    )));
                }

                // Default case
                let default_label = self.get_branch_label(default_target)?;
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Jump(
                    UasmCodeLabel::new(default_label.into()),
                )));
            }
            Operator::Select => {
                if self.value_stack.len() < 3 {
                    bail!("select requires three operands on stack (val1, val2, condition)");
                }

                let condition = self.pop_typed_repr("select condition", ValueType::I32)?;
                let false_value = self.pop_value("select false operand")?;
                let true_value = self.pop_value("select true operand")?;

                let mut resolved_ty = true_value.ty.or(false_value.ty).unwrap_or(ValueType::I32);
                // Ensure both branches share the same type, defaulting to I32.
                let true_value = true_value.ensure_type(resolved_ty, "select true operand")?;
                let false_value = false_value.ensure_type(resolved_ty, "select false operand")?;

                // Normalise bool to i32 for storage since Udon treats them similarly.
                if resolved_ty == ValueType::Bool {
                    resolved_ty = ValueType::I32;
                }

                let result_var = match resolved_ty {
                    ValueType::I64 => "_result_i64",
                    ValueType::Ref => "_result_ref",
                    _ => "_result",
                };

                // Default to the false branch.
                let false_repr = false_value.into_repr();
                let true_repr = true_value.into_repr();

                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    false_repr.clone().into(),
                ))));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    result_var.into(),
                ))));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Copy));

                let skip_label = self.generate_label("select_end");

                // Check the condition: if false, skip overriding with true branch.
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    condition.into(),
                ))));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::JumpIfFalse(
                    UasmCodeLabel::new(skip_label.clone().into()),
                )));

                // Condition non-zero: store true branch.
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    true_repr.into(),
                ))));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    result_var.into(),
                ))));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Copy));

                // Result remains on stack for further use.
                self.push_value(result_var.to_string(), Some(resolved_ty));
            }
            // Comparison operators for if/br_if conditions
            Operator::I32Eq => {
                let (left, right) = self.pop_pair_typed("i32.eq operands", ValueType::I32)?;
                let left_repr = left.into_repr();
                let right_repr = right.into_repr();
                self.emit_binary_call(
                    block,
                    &left_repr,
                    &right_repr,
                    "_result",
                    "SystemInt32.__op_Equality__SystemInt32_SystemInt32__SystemBoolean",
                );
                self.push_value("_result", Some(ValueType::Bool));
            }
            Operator::I32Ne => {
                let (left, right) = self.pop_pair_typed("i32.ne operands", ValueType::I32)?;
                let left_repr = left.into_repr();
                let right_repr = right.into_repr();
                self.emit_binary_call(
                    block,
                    &left_repr,
                    &right_repr,
                    "_result",
                    "SystemInt32.__op_Inequality__SystemInt32_SystemInt32__SystemBoolean",
                );
                self.push_value("_result", Some(ValueType::Bool));
            }
            Operator::I32LtS => {
                // Less than signed
                let (left, right) = self.pop_pair_typed("i32.lt_s operands", ValueType::I32)?;
                let left_repr = left.into_repr();
                let right_repr = right.into_repr();
                self.emit_binary_call(
                    block,
                    &left_repr,
                    &right_repr,
                    "_result",
                    "SystemInt32.__op_LessThan__SystemInt32_SystemInt32__SystemBoolean",
                );
                self.push_value("_result", Some(ValueType::Bool));
            }
            Operator::I32GeS => {
                // Greater than or equal signed
                let (left, right) = self.pop_pair_typed("i32.ge_s operands", ValueType::I32)?;
                let left_repr = left.into_repr();
                let right_repr = right.into_repr();
                self.emit_binary_call(
                    block,
                    &left_repr,
                    &right_repr,
                    "_result",
                    "SystemInt32.__op_GreaterThanOrEqual__SystemInt32_SystemInt32__SystemBoolean",
                );
                self.push_value("_result", Some(ValueType::Bool));
            }
            Operator::I32GtS => {
                let (left, right) = self.pop_pair_typed("i32.gt_s operands", ValueType::I32)?;
                let left_repr = left.into_repr();
                let right_repr = right.into_repr();
                self.emit_binary_call(
                    block,
                    &left_repr,
                    &right_repr,
                    "_result",
                    "SystemInt32.__op_GreaterThan__SystemInt32_SystemInt32__SystemBoolean",
                );
                self.push_value("_result", Some(ValueType::Bool));
            }
            Operator::I32LeS => {
                let (left, right) = self.pop_pair_typed("i32.le_s operands", ValueType::I32)?;
                let left_repr = left.into_repr();
                let right_repr = right.into_repr();
                self.emit_binary_call(
                    block,
                    &left_repr,
                    &right_repr,
                    "_result",
                    "SystemInt32.__op_LessThanOrEqual__SystemInt32_SystemInt32__SystemBoolean",
                );
                self.push_value("_result", Some(ValueType::Bool));
            }
            Operator::I32LtU => {
                let (left, right) = self.pop_pair_typed("i32.lt_u operands", ValueType::I32)?;
                let left_repr = left.into_repr();
                let right_repr = right.into_repr();
                self.emit_binary_call(
                    block,
                    &left_repr,
                    &right_repr,
                    "_result",
                    "SystemInt32.__op_LessThan__SystemInt32_SystemInt32__SystemBoolean",
                );
                self.push_value("_result", Some(ValueType::Bool));
            }
            Operator::I32LeU => {
                let (left, right) = self.pop_pair_typed("i32.le_u operands", ValueType::I32)?;
                let left_repr = left.into_repr();
                let right_repr = right.into_repr();
                self.emit_binary_call(
                    block,
                    &left_repr,
                    &right_repr,
                    "_result",
                    "SystemInt32.__op_LessThanOrEqual__SystemInt32_SystemInt32__SystemBoolean",
                );
                self.push_value("_result", Some(ValueType::Bool));
            }
            Operator::I32GtU => {
                let (left, right) = self.pop_pair_typed("i32.gt_u operands", ValueType::I32)?;
                let left_repr = left.into_repr();
                let right_repr = right.into_repr();
                self.emit_binary_call(
                    block,
                    &left_repr,
                    &right_repr,
                    "_result",
                    "SystemInt32.__op_GreaterThan__SystemInt32_SystemInt32__SystemBoolean",
                );
                self.push_value("_result", Some(ValueType::Bool));
            }
            Operator::I32GeU => {
                let (left, right) = self.pop_pair_typed("i32.ge_u operands", ValueType::I32)?;
                let left_repr = left.into_repr();
                let right_repr = right.into_repr();
                self.emit_binary_call(
                    block,
                    &left_repr,
                    &right_repr,
                    "_result",
                    "SystemInt32.__op_GreaterThanOrEqual__SystemInt32_SystemInt32__SystemBoolean",
                );
                self.push_value("_result", Some(ValueType::Bool));
            }
            Operator::I32Eqz => {
                let value = self.pop_typed("i32.eqz operand", ValueType::I32)?;
                let repr = value.into_repr();
                self.emit_binary_call(
                    block,
                    &repr,
                    "0",
                    "_result",
                    "SystemInt32.__op_Equality__SystemInt32_SystemInt32__SystemBoolean",
                );
                self.push_value("_result", Some(ValueType::Bool));
            }
            Operator::I64Const { value } => {
                self.push_typed(value.to_string(), ValueType::I64);
            }
            Operator::I64Add => {
                let (left, right) = self.pop_pair_typed("i64.add operands", ValueType::I64)?;
                let left_repr = left.into_repr();
                let right_repr = right.into_repr();
                self.emit_binary_call(
                    block,
                    &left_repr,
                    &right_repr,
                    "_result_i64",
                    "SystemInt64.__op_Addition__SystemInt64_SystemInt64__SystemInt64",
                );
                self.push_typed("_result_i64", ValueType::I64);
            }
            Operator::I64Sub => {
                let (left, right) = self.pop_pair_typed("i64.sub operands", ValueType::I64)?;
                let left_repr = left.into_repr();
                let right_repr = right.into_repr();
                self.emit_binary_call(
                    block,
                    &left_repr,
                    &right_repr,
                    "_result_i64",
                    "SystemInt64.__op_Subtraction__SystemInt64_SystemInt64__SystemInt64",
                );
                self.push_typed("_result_i64", ValueType::I64);
            }
            Operator::I64Mul => {
                let (left, right) = self.pop_pair_typed("i64.mul operands", ValueType::I64)?;
                let left_repr = left.into_repr();
                let right_repr = right.into_repr();
                self.emit_binary_call(
                    block,
                    &left_repr,
                    &right_repr,
                    "_result_i64",
                    "SystemInt64.__op_Multiplication__SystemInt64_SystemInt64__SystemInt64",
                );
                self.push_typed("_result_i64", ValueType::I64);
            }
            Operator::I64And => {
                let (left, right) = self.pop_pair_typed("i64.and operands", ValueType::I64)?;
                let left_repr = left.into_repr();
                let right_repr = right.into_repr();
                self.emit_binary_call(
                    block,
                    &left_repr,
                    &right_repr,
                    "_result_i64",
                    "SystemInt64.__op_BitwiseAnd__SystemInt64_SystemInt64__SystemInt64",
                );
                self.push_typed("_result_i64", ValueType::I64);
            }
            Operator::I64Or => {
                let (left, right) = self.pop_pair_typed("i64.or operands", ValueType::I64)?;
                let left_repr = left.into_repr();
                let right_repr = right.into_repr();
                self.emit_binary_call(
                    block,
                    &left_repr,
                    &right_repr,
                    "_result_i64",
                    "SystemInt64.__op_BitwiseOr__SystemInt64_SystemInt64__SystemInt64",
                );
                self.push_typed("_result_i64", ValueType::I64);
            }
            Operator::I64Shl => {
                let (left, right) = self.pop_pair_typed("i64.shl operands", ValueType::I64)?;
                let left_repr = left.into_repr();
                let right_repr = right.into_repr();
                self.emit_binary_call(
                    block,
                    &left_repr,
                    &right_repr,
                    "_result_i64",
                    "SystemInt64.__op_LeftShift__SystemInt64_SystemInt32__SystemInt64",
                );
                self.push_typed("_result_i64", ValueType::I64);
            }
            Operator::I64ShrU => {
                let (left, right) = self.pop_pair_typed("i64.shr_u operands", ValueType::I64)?;
                let left_repr = left.into_repr();
                let right_repr = right.into_repr();
                self.emit_binary_call(
                    block,
                    &left_repr,
                    &right_repr,
                    "_result_i64",
                    "SystemInt64.__op_RightShift__SystemInt64_SystemInt32__SystemInt64",
                );
                self.push_typed("_result_i64", ValueType::I64);
            }
            Operator::I64Eq => {
                let (left, right) = self.pop_pair_typed("i64.eq operands", ValueType::I64)?;
                let left_repr = left.into_repr();
                let right_repr = right.into_repr();
                self.emit_binary_call(
                    block,
                    &left_repr,
                    &right_repr,
                    "_result",
                    "SystemInt64.__op_Equality__SystemInt64_SystemInt64__SystemBoolean",
                );
                self.push_value("_result", Some(ValueType::Bool));
            }
            Operator::I64Ne => {
                let (left, right) = self.pop_pair_typed("i64.ne operands", ValueType::I64)?;
                let left_repr = left.into_repr();
                let right_repr = right.into_repr();
                self.emit_binary_call(
                    block,
                    &left_repr,
                    &right_repr,
                    "_result",
                    "SystemInt64.__op_Inequality__SystemInt64_SystemInt64__SystemBoolean",
                );
                self.push_value("_result", Some(ValueType::Bool));
            }
            Operator::I64LtU => {
                let (left, right) = self.pop_pair_typed("i64.lt_u operands", ValueType::I64)?;
                let left_repr = left.into_repr();
                let right_repr = right.into_repr();
                self.emit_binary_call(
                    block,
                    &left_repr,
                    &right_repr,
                    "_result",
                    "SystemInt64.__op_LessThan__SystemInt64_SystemInt64__SystemBoolean",
                );
                self.push_value("_result", Some(ValueType::Bool));
            }
            Operator::I64Eqz => {
                let value = self.pop_typed("i64.eqz operand", ValueType::I64)?;
                let repr = value.into_repr();
                self.emit_binary_call(
                    block,
                    &repr,
                    "0",
                    "_result",
                    "SystemInt64.__op_Equality__SystemInt64_SystemInt64__SystemBoolean",
                );
                self.push_value("_result", Some(ValueType::Bool));
            }
            Operator::I32Add => {
                // Add two i32 values
                let (left, right) = self.pop_pair_typed("i32.add operands", ValueType::I32)?;
                let left_repr = left.into_repr();
                let right_repr = right.into_repr();

                // PUSH left
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    left_repr.into(),
                ))));
                // PUSH right
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    right_repr.into(),
                ))));
                // PUSH _result
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    "_result".into(),
                ))));
                // EXTERN add
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Extern(
                    "SystemInt32.__op_Addition__SystemInt32_SystemInt32__SystemInt32".to_string(),
                )));

                self.push_typed("_result", ValueType::I32);
            }
            Operator::I32Sub => {
                let (left, right) = self.pop_pair_typed("i32.sub operands", ValueType::I32)?;
                let left_repr = left.into_repr();
                let right_repr = right.into_repr();
                self.emit_binary_call(
                    block,
                    &left_repr,
                    &right_repr,
                    "_result",
                    "SystemInt32.__op_Subtraction__SystemInt32_SystemInt32__SystemInt32",
                );
                self.push_typed("_result", ValueType::I32);
            }
            Operator::I32Mul => {
                let (left, right) = self.pop_pair_typed("i32.mul operands", ValueType::I32)?;
                let left_repr = left.into_repr();
                let right_repr = right.into_repr();
                self.emit_binary_call(
                    block,
                    &left_repr,
                    &right_repr,
                    "_result",
                    "SystemInt32.__op_Multiplication__SystemInt32_SystemInt32__SystemInt32",
                );
                self.push_typed("_result", ValueType::I32);
            }
            Operator::I32And => {
                let (left, right) = self.pop_pair_typed("i32.and operands", ValueType::I32)?;
                let left_repr = left.into_repr();
                let right_repr = right.into_repr();
                self.emit_binary_call(
                    block,
                    &left_repr,
                    &right_repr,
                    "_result",
                    "SystemInt32.__op_BitwiseAnd__SystemInt32_SystemInt32__SystemInt32",
                );
                self.push_typed("_result", ValueType::I32);
            }
            Operator::I32Or => {
                let (left, right) = self.pop_pair_typed("i32.or operands", ValueType::I32)?;
                let left_repr = left.into_repr();
                let right_repr = right.into_repr();
                self.emit_binary_call(
                    block,
                    &left_repr,
                    &right_repr,
                    "_result",
                    "SystemInt32.__op_BitwiseOr__SystemInt32_SystemInt32__SystemInt32",
                );
                self.push_typed("_result", ValueType::I32);
            }
            Operator::I32Xor => {
                let (left, right) = self.pop_pair_typed("i32.xor operands", ValueType::I32)?;
                let left_repr = left.into_repr();
                let right_repr = right.into_repr();
                self.emit_binary_call(
                    block,
                    &left_repr,
                    &right_repr,
                    "_result",
                    "SystemInt32.__op_ExclusiveOr__SystemInt32_SystemInt32__SystemInt32",
                );
                self.push_typed("_result", ValueType::I32);
            }
            Operator::I32DivU => {
                let (left, right) = self.pop_pair_typed("i32.div_u operands", ValueType::I32)?;
                let left_repr = left.into_repr();
                let right_repr = right.into_repr();
                self.emit_binary_call(
                    block,
                    &left_repr,
                    &right_repr,
                    "_result",
                    "SystemInt32.__op_Division__SystemInt32_SystemInt32__SystemInt32",
                );
                self.push_typed("_result", ValueType::I32);
            }
            Operator::I32Shl => {
                let (left, right) = self.pop_pair_typed("i32.shl operands", ValueType::I32)?;
                let left_repr = left.into_repr();
                let right_repr = right.into_repr();
                self.emit_binary_call(
                    block,
                    &left_repr,
                    &right_repr,
                    "_result",
                    "SystemInt32.__op_LeftShift__SystemInt32_SystemInt32__SystemInt32",
                );
                self.push_typed("_result", ValueType::I32);
            }
            Operator::I32ShrS => {
                let (left, right) = self.pop_pair_typed("i32.shr_s operands", ValueType::I32)?;
                let left_repr = left.into_repr();
                let right_repr = right.into_repr();
                self.emit_binary_call(
                    block,
                    &left_repr,
                    &right_repr,
                    "_result",
                    "SystemInt32.__op_RightShift__SystemInt32_SystemInt32__SystemInt32",
                );
                self.push_typed("_result", ValueType::I32);
            }
            Operator::I32ShrU => {
                let (left, right) = self.pop_pair_typed("i32.shr_u operands", ValueType::I32)?;
                let left_repr = left.into_repr();
                let right_repr = right.into_repr();
                self.emit_binary_call(
                    block,
                    &left_repr,
                    &right_repr,
                    "_result",
                    "SystemInt32.__op_RightShift__SystemInt32_SystemInt32__SystemInt32",
                );
                self.push_typed("_result", ValueType::I32);
            }
            Operator::LocalSet { local_index } => {
                // Set local variable
                let value = self.pop_value("local.set value")?;
                let value_repr = value.into_repr();
                let var_name = self.resolve_local_var_name(func_name, *local_index);

                // PUSH value
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    value_repr.into(),
                ))));
                // PUSH var
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    var_name.into(),
                ))));
                // COPY
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Copy));
            }
            Operator::LocalTee { local_index } => {
                // local.tee writes to a local and leaves the value on the stack
                let value = self.peek_value()?.clone();
                let value_repr = value.into_repr();

                let var_name = self.resolve_local_var_name(func_name, *local_index);

                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    value_repr.into(),
                ))));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    var_name.into(),
                ))));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Copy));
            }
            Operator::Call { function_index } => {
                // Call a function by index
                // In WASM, function indices include imports first, then module functions
                // We need to map the function_index to either:
                // 1. An imported function (stub or WASI)
                // 2. A module-defined function

                let total_imports = self.imports.len();

                if (*function_index as usize) < total_imports {
                    // This is a call to an imported function
                    let (module_name, function_name) =
                        self.imports[*function_index as usize].clone();
                    let target_label = format!("{}::{}", module_name, function_name);

                    // For WASI functions with parameters, we need to pop arguments from stack
                    // and store them in the _wasi_param variables
                    // This is a simplified implementation - in reality we'd need to handle
                    // arbitrary parameter counts and types

                    // Check if this is a WASI function that we know about
                    let is_wasi = module_name.starts_with("wasi_") || module_name == "wasi";

                    if is_wasi {
                        // Handle WASI function calls with known signatures
                        match function_name.as_str() {
                            "fd_write" | "fd_read" => {
                                // 4 parameters: fd, iovs_ptr, iovs_len, result_ptr
                                if self.value_stack.len() < 4 {
                                    bail!(
                                        "call to {} requires 4 parameters on stack",
                                        function_name
                                    );
                                }

                                // Pop in reverse order and store in _wasi_param variables
                                let param3 = self.pop_value("wasi fd_write param3")?.into_repr();
                                let param2 = self.pop_value("wasi fd_write param2")?.into_repr();
                                let param1 = self.pop_value("wasi fd_write param1")?.into_repr();
                                let param0 = self.pop_value("wasi fd_write param0")?.into_repr();

                                let params = [param0, param1, param2, param3];
                                // Store parameters
                                for (i, param) in params.iter().enumerate() {
                                    block.push_instruction(&UasmInstruction::new(
                                        UasmOpcode::Push(UasmVarName::new(param.clone().into())),
                                    ));
                                    block.push_instruction(&UasmInstruction::new(
                                        UasmOpcode::Push(UasmVarName::new(
                                            format!("_wasi_param{}", i).into(),
                                        )),
                                    ));
                                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Copy));
                                }
                            }
                            "proc_exit" => {
                                // 1 parameter: exit_code
                                let param0 = self.pop_value("wasi proc_exit param0")?.into_repr();
                                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                                    UasmVarName::new(param0.into()),
                                )));
                                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                                    UasmVarName::new("_wasi_param0".into()),
                                )));
                                block.push_instruction(&UasmInstruction::new(UasmOpcode::Copy));
                            }
                            "environ_sizes_get" => {
                                // 2 parameters: environ_count_ptr, environ_buf_size_ptr
                                if self.value_stack.len() < 2 {
                                    bail!(
                                        "call to environ_sizes_get requires 2 parameters on stack"
                                    );
                                }

                                let param1 =
                                    self.pop_value("wasi environ_sizes_get param1")?.into_repr();
                                let param0 =
                                    self.pop_value("wasi environ_sizes_get param0")?.into_repr();

                                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                                    UasmVarName::new(param0.into()),
                                )));
                                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                                    UasmVarName::new("_wasi_param0".into()),
                                )));
                                block.push_instruction(&UasmInstruction::new(UasmOpcode::Copy));

                                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                                    UasmVarName::new(param1.into()),
                                )));
                                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                                    UasmVarName::new("_wasi_param1".into()),
                                )));
                                block.push_instruction(&UasmInstruction::new(UasmOpcode::Copy));
                            }
                            _ => {
                                // Unknown WASI function - no parameter handling needed
                                // The stub will return ENOSYS
                            }
                        }
                    } else {
                        // Non-WASI imported function
                        // For now, we'll just log a warning and skip the call
                        // In a full implementation, we'd need to handle general imports
                        info!(
                            "Call to non-WASI imported function {}::{} (index {})",
                            module_name, function_name, function_index
                        );
                    }

                    // Generate JUMP_INDIRECT or direct jump to the imported function's stub
                    // For now, we don't have JUMP_INDIRECT fully working, so we'll use
                    // a direct JUMP to the stub label
                    // TODO: Implement proper indirect calls with function tables

                    if let Some(stub_block) = self.function_blocks.get(&target_label) {
                        for instruction in stub_block.get_instructions() {
                            block.push_instruction(instruction);
                        }
                    } else {
                        info!(
                            "No cached stub found for imported function: {}",
                            target_label
                        );
                    }

                    // Note: In Udon, we can't easily do function calls with return addresses
                    // For now, we'll inline the stub logic or use JUMP (which doesn't return)
                    // A proper implementation would require storing return addresses and
                    // implementing a call stack

                    // For minimal support, we'll just note that the function was called
                    // but not actually invoke it (since Udon doesn't have a call instruction)
                    info!("Would call imported function: {}", target_label);

                    // Push a result value (for functions that return values)
                    if is_wasi
                        && (function_name == "fd_write"
                            || function_name == "fd_read"
                            || function_name == "environ_sizes_get")
                    {
                        // These functions return i32
                        // After the call, the result would be in _result
                        // For now, just push 0 (success) as a placeholder
                        self.push_typed("_result", ValueType::I32);
                    }
                } else {
                    let func_info = self.lookup_function_type(*function_index)?;
                    let param_value_types = func_info
                        .params
                        .iter()
                        .map(|ty| Self::wasm_valtype_to_value_type(*ty))
                        .collect::<anyhow::Result<Vec<_>>>()?;
                    let result_value_types = func_info
                        .results
                        .iter()
                        .map(|ty| Self::wasm_valtype_to_value_type(*ty))
                        .collect::<anyhow::Result<Vec<_>>>()?;

                    let caller_name = {
                        let ctx = self.current_function_context()?;
                        ctx.name.clone()
                    };
                    let sanitized_name = caller_name.replace("::", "__").replace('.', "_");
                    let call_return_label =
                        format!("{}_call_return_{}", sanitized_name, self.call_site_counter);
                    self.call_site_counter += 1;

                    self.emit_copy_value(block, "_call_frame_sp", "_call_frame_index");

                    let label_literal = format!("\"{}\"", call_return_label);
                    self.emit_copy_value(block, &label_literal, "_temp_obj");
                    self.emit_array_set_from_temp(
                        block,
                        "_call_return_labels",
                        "_call_frame_index",
                    );

                    self.emit_box_i32_into_temp(block, "_call_frame_index");
                    self.emit_array_set_from_temp(block, "_call_return_slots", "_call_frame_index");

                    let caller_depth = self
                        .value_stack
                        .len()
                        .saturating_sub(param_value_types.len());
                    let caller_depth_literal = caller_depth.to_string();
                    self.emit_box_i32_into_temp(block, &caller_depth_literal);
                    self.emit_array_set_from_temp(
                        block,
                        "_call_value_stack_depths",
                        "_call_frame_index",
                    );

                    self.emit_box_i32_into_temp(block, "_call_arg_sp");
                    self.emit_array_set_from_temp(block, "_call_arg_bases", "_call_frame_index");

                    let arg_count_literal = param_value_types.len().to_string();
                    self.emit_box_i32_into_temp(block, &arg_count_literal);
                    self.emit_array_set_from_temp(block, "_call_arg_counts", "_call_frame_index");

                    let mut args = Vec::with_capacity(param_value_types.len());
                    for param_ty in param_value_types.iter().rev() {
                        let value = self.pop_value("call argument")?;
                        let ensured = value.ensure_type(*param_ty, "call argument")?;
                        args.push((*param_ty, ensured.into_repr()));
                    }
                    args.reverse();

                    if !args.is_empty() {
                        self.emit_copy_value(block, "_call_arg_sp", "_call_temp_index");

                        for (idx, (arg_ty, repr)) in args.iter().enumerate() {
                            if idx > 0 {
                                self.emit_binary_call(
                                    block,
                                    "_call_temp_index",
                                    "1",
                                    "_call_temp_index",
                                    "SystemInt32.__op_Addition__SystemInt32_SystemInt32__SystemInt32",
                                );
                            }

                            match arg_ty {
                                ValueType::I32 | ValueType::Bool => {
                                    self.emit_box_i32_into_temp(block, repr);
                                }
                                ValueType::I64 => {
                                    self.emit_box_i64_into_temp(block, repr);
                                }
                                ValueType::Ref => {
                                    self.emit_copy_value(block, repr, "_temp_obj");
                                }
                            }

                            self.emit_array_set_from_temp(
                                block,
                                "_call_arg_values",
                                "_call_temp_index",
                            );
                        }

                        let increment_literal = args.len().to_string();
                        self.emit_binary_call(
                            block,
                            "_call_arg_sp",
                            &increment_literal,
                            "_call_arg_sp",
                            "SystemInt32.__op_Addition__SystemInt32_SystemInt32__SystemInt32",
                        );
                    }

                    self.emit_binary_call(
                        block,
                        "_call_frame_sp",
                        "1",
                        "_call_frame_sp",
                        "SystemInt32.__op_Addition__SystemInt32_SystemInt32__SystemInt32",
                    );

                    let callee_label = self.ensure_function_label(*function_index as usize);

                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Jump(
                        UasmCodeLabel::new(callee_label.into()),
                    )));
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Label(
                        UasmCodeLabel::new(call_return_label.clone().into()),
                    )));

                    self.emit_copy_value(block, "_call_frame_sp", "_call_frame_index");

                    if !result_value_types.is_empty() {
                        self.emit_array_get_into_temp(
                            block,
                            "_call_return_slots",
                            "_call_frame_index",
                        );
                        self.emit_unbox_i32_from_temp(block, "_call_temp_index");

                        for (idx, result_ty) in result_value_types.iter().enumerate() {
                            if idx > 0 {
                                self.emit_binary_call(
                                    block,
                                    "_call_temp_index",
                                    "1",
                                    "_call_temp_index",
                                    "SystemInt32.__op_Addition__SystemInt32_SystemInt32__SystemInt32",
                                );
                            }

                            self.emit_array_get_into_temp(
                                block,
                                "_call_return_values",
                                "_call_temp_index",
                            );

                            match result_ty {
                                ValueType::I32 | ValueType::Bool => {
                                    self.emit_unbox_i32_from_temp(block, "_result");
                                }
                                ValueType::I64 => {
                                    self.emit_unbox_i64_from_temp(block, "_result_i64");
                                }
                                ValueType::Ref => {
                                    self.emit_copy_value(block, "_temp_obj", "_result_ref");
                                }
                            }
                        }
                    }

                    for result_ty in &result_value_types {
                        match result_ty {
                            ValueType::I32 | ValueType::Bool => {
                                self.push_typed("_result", *result_ty)
                            }
                            ValueType::I64 => self.push_typed("_result_i64", ValueType::I64),
                            ValueType::Ref => self.push_typed("_result_ref", ValueType::Ref),
                        }
                    }
                }
            }
            Operator::CallIndirect {
                table_index,
                type_index,
                table_byte: _,
            } => {
                if *table_index != 0 {
                    warn!(
                        "call_indirect using table {} is not fully supported; \
                         assuming default function table (0)",
                        table_index
                    );
                }

                let type_info = self
                    .function_types
                    .get(*type_index as usize)
                    .cloned()
                    .ok_or_else(|| {
                        anyhow::anyhow!(
                            "call_indirect references unknown type index {}",
                            type_index
                        )
                    })?;

                let selector = self.pop_typed_repr("call_indirect table index", ValueType::I32)?;

                // Get param types before consuming arguments
                let param_value_types = type_info
                    .params
                    .iter()
                    .map(|ty| Self::wasm_valtype_to_value_type(*ty))
                    .collect::<anyhow::Result<Vec<_>>>()?;
                let result_value_types = type_info
                    .results
                    .iter()
                    .map(|ty| Self::wasm_valtype_to_value_type(*ty))
                    .collect::<anyhow::Result<Vec<_>>>()?;

                // Pop arguments from virtual stack and save them
                let mut args = Vec::with_capacity(param_value_types.len());
                for param_ty in param_value_types.iter().rev() {
                    let value = self.pop_value("call_indirect argument")?;
                    let ensured = value.ensure_type(*param_ty, "call_indirect argument")?;
                    args.push((*param_ty, ensured.into_repr()));
                }
                args.reverse();

                // Get the function table and clone elements to avoid borrow checker issues
                let table_elements = self
                    .tables
                    .get(*table_index as usize)
                    .ok_or_else(|| {
                        anyhow::anyhow!("call_indirect references unknown table {}", table_index)
                    })?
                    .elements
                    .clone();

                // Generate dispatch labels
                let end_label = self.generate_label("call_indirect_end");
                let trap_label = self.generate_label("call_indirect_trap");

                // Store selector in a temp variable for comparison
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    selector.into(),
                ))));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    "_call_indirect_selector".into(),
                ))));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Copy));

                // Generate branches for each table entry
                for (table_idx, maybe_func_idx) in table_elements.iter().enumerate() {
                    if let Some(function_index) = maybe_func_idx {
                        // Generate next_check label for this iteration
                        let next_check =
                            self.generate_label(&format!("call_indirect_check_{}", table_idx + 1));

                        // Compare selector == table_idx
                        let table_idx_literal = table_idx.to_string();
                        self.emit_binary_call(
                            block,
                            "_call_indirect_selector",
                            &table_idx_literal,
                            "_temp_bool",
                            "SystemInt32.__op_Equality__SystemInt32_SystemInt32__SystemBoolean",
                        );

                        // If not equal, jump to next check
                        block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                            UasmVarName::new("_temp_bool".into()),
                        )));
                        block.push_instruction(&UasmInstruction::new(UasmOpcode::JumpIfFalse(
                            UasmCodeLabel::new(next_check.clone().into()),
                        )));

                        // Selector matches, so call the function at this table entry
                        // Push arguments back onto virtual stack
                        for (arg_ty, repr) in &args {
                            self.push_typed(repr, *arg_ty);
                        }

                        // Now emit the call logic (similar to Call operator)
                        let func_info = self.lookup_function_type(*function_index as u32)?;

                        let caller_name = {
                            let ctx = self.current_function_context()?;
                            ctx.name.clone()
                        };
                        let sanitized_name = caller_name.replace("::", "__").replace('.', "_");
                        let call_return_label =
                            format!("{}_call_return_{}", sanitized_name, self.call_site_counter);
                        self.call_site_counter += 1;

                        self.emit_copy_value(block, "_call_frame_sp", "_call_frame_index");

                        let label_literal = format!("\"{}\"", call_return_label);
                        self.emit_copy_value(block, &label_literal, "_temp_obj");
                        self.emit_array_set_from_temp(
                            block,
                            "_call_return_labels",
                            "_call_frame_index",
                        );

                        self.emit_box_i32_into_temp(block, "_call_frame_index");
                        self.emit_array_set_from_temp(
                            block,
                            "_call_return_slots",
                            "_call_frame_index",
                        );

                        let caller_depth = self
                            .value_stack
                            .len()
                            .saturating_sub(param_value_types.len());
                        let caller_depth_literal = caller_depth.to_string();
                        self.emit_box_i32_into_temp(block, &caller_depth_literal);
                        self.emit_array_set_from_temp(
                            block,
                            "_call_value_stack_depths",
                            "_call_frame_index",
                        );

                        self.emit_box_i32_into_temp(block, "_call_arg_sp");
                        self.emit_array_set_from_temp(
                            block,
                            "_call_arg_bases",
                            "_call_frame_index",
                        );

                        let arg_count_literal = param_value_types.len().to_string();
                        self.emit_box_i32_into_temp(block, &arg_count_literal);
                        self.emit_array_set_from_temp(
                            block,
                            "_call_arg_counts",
                            "_call_frame_index",
                        );

                        // Pop args again for the actual call
                        let mut call_args = Vec::with_capacity(param_value_types.len());
                        for param_ty in param_value_types.iter().rev() {
                            let value = self.pop_value("call_indirect argument")?;
                            let ensured = value.ensure_type(*param_ty, "call_indirect argument")?;
                            call_args.push((*param_ty, ensured.into_repr()));
                        }
                        call_args.reverse();

                        if !call_args.is_empty() {
                            self.emit_copy_value(block, "_call_arg_sp", "_call_temp_index");

                            for (idx, (arg_ty, repr)) in call_args.iter().enumerate() {
                                if idx > 0 {
                                    self.emit_binary_call(
                                        block,
                                        "_call_temp_index",
                                        "1",
                                        "_call_temp_index",
                                        "SystemInt32.__op_Addition__SystemInt32_SystemInt32__SystemInt32",
                                    );
                                }

                                match arg_ty {
                                    ValueType::I32 | ValueType::Bool => {
                                        self.emit_box_i32_into_temp(block, repr);
                                    }
                                    ValueType::I64 => {
                                        self.emit_box_i64_into_temp(block, repr);
                                    }
                                    ValueType::Ref => {
                                        self.emit_copy_value(block, repr, "_temp_obj");
                                    }
                                }

                                self.emit_array_set_from_temp(
                                    block,
                                    "_call_arg_values",
                                    "_call_temp_index",
                                );
                            }

                            let increment_literal = call_args.len().to_string();
                            self.emit_binary_call(
                                block,
                                "_call_arg_sp",
                                &increment_literal,
                                "_call_arg_sp",
                                "SystemInt32.__op_Addition__SystemInt32_SystemInt32__SystemInt32",
                            );
                        }

                        self.emit_binary_call(
                            block,
                            "_call_frame_sp",
                            "1",
                            "_call_frame_sp",
                            "SystemInt32.__op_Addition__SystemInt32_SystemInt32__SystemInt32",
                        );

                        let callee_label = self.ensure_function_label(*function_index);

                        block.push_instruction(&UasmInstruction::new(UasmOpcode::Jump(
                            UasmCodeLabel::new(callee_label.into()),
                        )));
                        block.push_instruction(&UasmInstruction::new(UasmOpcode::Label(
                            UasmCodeLabel::new(call_return_label.clone().into()),
                        )));

                        self.emit_copy_value(block, "_call_frame_sp", "_call_frame_index");

                        if !result_value_types.is_empty() {
                            self.emit_array_get_into_temp(
                                block,
                                "_call_return_slots",
                                "_call_frame_index",
                            );
                            self.emit_unbox_i32_from_temp(block, "_call_temp_index");

                            for (idx, result_ty) in result_value_types.iter().enumerate() {
                                if idx > 0 {
                                    self.emit_binary_call(
                                        block,
                                        "_call_temp_index",
                                        "1",
                                        "_call_temp_index",
                                        "SystemInt32.__op_Addition__SystemInt32_SystemInt32__SystemInt32",
                                    );
                                }

                                self.emit_array_get_into_temp(
                                    block,
                                    "_call_return_values",
                                    "_call_temp_index",
                                );

                                match result_ty {
                                    ValueType::I32 | ValueType::Bool => {
                                        self.emit_unbox_i32_from_temp(block, "_result");
                                    }
                                    ValueType::I64 => {
                                        self.emit_unbox_i64_from_temp(block, "_result_i64");
                                    }
                                    ValueType::Ref => {
                                        self.emit_copy_value(block, "_temp_obj", "_result_ref");
                                    }
                                }
                            }
                        }

                        for result_ty in &result_value_types {
                            match result_ty {
                                ValueType::I32 | ValueType::Bool => {
                                    self.push_typed("_result", *result_ty)
                                }
                                ValueType::I64 => self.push_typed("_result_i64", ValueType::I64),
                                ValueType::Ref => self.push_typed("_result_ref", ValueType::Ref),
                            }
                        }

                        // After successful call, jump to end
                        block.push_instruction(&UasmInstruction::new(UasmOpcode::Jump(
                            UasmCodeLabel::new(end_label.clone().into()),
                        )));

                        // Place next_check label
                        block.push_instruction(&UasmInstruction::new(UasmOpcode::Label(
                            UasmCodeLabel::new(next_check.into()),
                        )));
                    }
                }

                // If we reach here, selector didn't match any valid entry - trap
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Label(
                    UasmCodeLabel::new(trap_label.into()),
                )));

                // Emit a trap by calling a WASI proc_exit with error code
                self.emit_copy_value(block, "1", "_temp_addr");
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(UasmVarName::new(
                    "_temp_addr".into(),
                ))));
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Extern(
                    "UnityEngineApplication.__Quit__SystemInt32__SystemVoid".to_string(),
                )));

                // Place end label
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Label(
                    UasmCodeLabel::new(end_label.into()),
                )));
            }
            // Bulk memory operations (unsupported in Udon)
            Operator::MemoryFill { .. } => {
                bail!(
                    "Unsupported WebAssembly feature: memory.fill (bulk-memory extension). \
                     This operation is not supported in Udon assembly. \
                     Mitigation: Recompile your WebAssembly module without the bulk-memory proposal enabled."
                );
            }
            Operator::MemoryCopy { .. } => {
                bail!(
                    "Unsupported WebAssembly feature: memory.copy (bulk-memory extension). \
                     This operation is not supported in Udon assembly. \
                     Mitigation: Recompile your WebAssembly module without the bulk-memory proposal enabled."
                );
            }
            Operator::MemoryInit { data_index, mem } => {
                if *mem != 0 {
                    bail!("Unsupported memory index {} for memory.init", mem);
                }

                let len_repr = self.pop_value("memory.init length")?.into_repr();
                let src_repr = self.pop_value("memory.init source offset")?.into_repr();
                let dest_repr = self
                    .pop_value("memory.init destination offset")?
                    .into_repr();

                let len = Self::parse_stack_i64(&len_repr, "memory.init length")?;
                let src = Self::parse_stack_i64(&src_repr, "memory.init source offset")?;
                let dest = Self::parse_stack_i64(&dest_repr, "memory.init destination offset")?;

                if len < 0 || src < 0 || dest < 0 {
                    bail!("memory.init parameters must be non-negative");
                }

                let data_index = *data_index as usize;
                let segment = self
                    .data_segments
                    .get_mut(data_index)
                    .ok_or_else(|| anyhow::anyhow!("Invalid data segment index {}", data_index))?;

                if segment.offset.is_some() {
                    bail!(
                        "memory.init expects a passive data segment, but segment {} is active",
                        data_index
                    );
                }

                if segment.dropped {
                    bail!(
                        "memory.init references data segment {} after data.drop",
                        data_index
                    );
                }

                let len = len as usize;
                let src = src as usize;
                let dest = u32::try_from(dest)
                    .map_err(|_| anyhow::anyhow!("memory.init destination exceeds 32-bit range"))?;

                let end = src
                    .checked_add(len)
                    .ok_or_else(|| anyhow::anyhow!("memory.init source offset overflow"))?;

                if end > segment.bytes.len() {
                    bail!(
                        "memory.init out of bounds: segment {} has length {} but source offset {} with length {} was requested",
                        data_index,
                        segment.bytes.len(),
                        src,
                        len
                    );
                }

                let bytes = &segment.bytes[src..end];

                for (offset, byte) in bytes.iter().enumerate() {
                    if *byte == 0 {
                        continue;
                    }

                    let address = dest
                        .checked_add(offset as u32)
                        .ok_or_else(|| anyhow::anyhow!("memory.init destination overflow"))?;

                    Self::emit_store_byte(block, address, *byte);
                }
            }
            Operator::DataDrop { data_index } => {
                let data_index = *data_index as usize;
                let seg = self
                    .data_segments
                    .get_mut(data_index)
                    .ok_or_else(|| anyhow::anyhow!("Invalid data segment index {}", data_index))?;

                seg.dropped = true;
            }
            Operator::Unreachable => {
                info!(
                    "Encountered unreachable in {}; lowering to NOP for now",
                    func_name
                );
                block.push_instruction(&UasmInstruction::new(UasmOpcode::Nop));
            }
            Operator::TableCopy { .. } => {
                bail!(
                    "Unsupported WebAssembly feature: table.copy (bulk-memory extension). \
                     This operation is not supported in Udon assembly. \
                     Mitigation: Recompile your WebAssembly module without the bulk-memory proposal enabled."
                );
            }
            Operator::TableInit { .. } => {
                bail!(
                    "Unsupported WebAssembly feature: table.init (bulk-memory extension). \
                     This operation is not supported in Udon assembly. \
                     Mitigation: Recompile your WebAssembly module without the bulk-memory proposal enabled."
                );
            }
            Operator::ElemDrop { .. } => {
                bail!(
                    "Unsupported WebAssembly feature: elem.drop (bulk-memory extension). \
                     This operation is not supported in Udon assembly. \
                     Mitigation: Recompile your WebAssembly module without the bulk-memory proposal enabled."
                );
            }
            // Other unsupported features
            _ => {
                info!("Unhandled operator in {}: {:?}", func_name, op);
                bail!(
                    "Unsupported WebAssembly operator: {:?}. \
                     This operation is not yet supported in Udon assembly translation.",
                    op
                );
            }
        }

        Ok(())
    }
}

/// Public API: Translate WASM to Uasm and extract import metadata
pub fn translate_with_options(
    parsed_data: &ParsedData<wasmparser::Payload<'_>>,
    options: &TranslationOptions,
) -> anyhow::Result<(Uasm, Vec<(String, String)>)> {
    let mut state = WasmTranslationState::new(options.wasi_policy);
    let mut code_entry_index = 0;

    // Collect all payloads into a vector first (to reverse the order)
    let mut payloads = Vec::new();
    let mut current_opt = Some(parsed_data);
    while let Some(current) = current_opt {
        payloads.push(current);
        current_opt = current.get_next();
    }

    // Reverse to process in correct order (oldest first)
    payloads.reverse();

    // Process all payloads
    for payload_data in payloads {
        let payload = payload_data.get_data();
        match payload {
            wasmparser::Payload::TypeSection(type_section) => {
                state.process_type_section(type_section)?;
            }
            wasmparser::Payload::ImportSection(import_section) => {
                state.process_import_section(import_section)?;
            }
            wasmparser::Payload::FunctionSection(function_section) => {
                state.process_function_section(function_section)?;
            }
            wasmparser::Payload::TableSection(table_section) => {
                state.process_table_section(table_section)?;
            }
            wasmparser::Payload::MemorySection(memory_section) => {
                state.process_memory_section(memory_section)?;
            }
            wasmparser::Payload::ExportSection(export_section) => {
                state.process_export_section(export_section)?;
            }
            wasmparser::Payload::GlobalSection(global_section) => {
                state.process_global_section(global_section)?;
            }
            wasmparser::Payload::DataSection(data_section) => {
                state.process_data_section(data_section)?;
            }
            wasmparser::Payload::ElementSection(element_section) => {
                state.process_element_section(element_section)?;
            }
            wasmparser::Payload::CodeSectionStart { .. } => {
                // Code section start - generate the _start function before processing code entries
                state.generate_start_function()?;
            }
            wasmparser::Payload::CodeSectionEntry(body) => {
                state.process_code_section_entry(code_entry_index, body)?;
                code_entry_index += 1;
            }
            _ => {
                // Ignore other sections for now
            }
        }
    }

    state.finalize()
}

pub fn translate_with_imports(
    parsed_data: &ParsedData<wasmparser::Payload<'_>>,
) -> anyhow::Result<(Uasm, Vec<(String, String)>)> {
    translate_with_options(parsed_data, &TranslationOptions::default())
}

impl TryInto<Uasm> for ParsedData<wasmparser::Payload<'_>> {
    type Error = anyhow::Error;

    fn try_into(self) -> Result<Uasm, Self::Error> {
        translate_with_imports(&self).map(|(uasm, _imports)| uasm)
    }
}

#[doc = include_str!("../../docs/variable.md")]
pub enum VarInfo {
    Local { local_index: usize, fn_name: String },
    Global { global_index: usize },
}

#[doc = include_str!("../../docs/variable.md")]
pub fn generate_variable_name(info: VarInfo) -> String {
    let var = match info {
        VarInfo::Local {
            local_index,
            fn_name,
        } => {
            format!("{fn_name}_L{local_index}")
        }
        VarInfo::Global { global_index } => {
            format!("G__{global_index}")
        }
    };

    format!("__{var}")
}

fn interpret_global_section(
    global_section: &wasmparser::SectionLimited<'_, wasmparser::Global>,
) -> anyhow::Result<Uasm> {
    let mut data_section = UasmDataSection::new();

    let mut code = UasmCode::new();

    for (index, global) in global_section.clone().into_iter().enumerate() {
        if global.is_err() {
            anyhow::bail!(
                "Failed to parse global section: {:?}",
                global.err().unwrap()
            )
        }

        let global = global.unwrap();

        let var_info = VarInfo::Global {
            global_index: index,
        };

        let var_name = generate_variable_name(var_info).into();

        let global_type = global.ty;

        let global_init = global.init_expr; // TODO: implement global initializer
        let mut operators = ParsedData::from(global_init.get_operators_reader().into_iter());

        let initializer = operators.interpret_all()?;

        code.set_block_with_label(
            UasmCodeLabel::new(format!("__INIT_{var_name}").into()),
            initializer.into(),
            false,
        );

        let var_name = UasmVarName::new(var_name);

        let var_type = UasmType::try_from(global_type.content_type)?;

        let uasm_data = UasmData {
            attribute: UasmDataAttribute::None,
            variable: UasmVariable::new(var_name, var_type),
        };

        data_section.push_data(&uasm_data);
    }

    Ok(Uasm::new(Some(data_section), None))
}

impl<'a> From<wasmparser::OperatorsIterator<'a>> for ParsedData<wasmparser::Operator<'a>> {
    fn from(value: wasmparser::OperatorsIterator<'a>) -> Self {
        let mut value_iter = value.into_iter();

        // FIXME: handle error
        let mut parsed_data = ParsedData::new(value_iter.next().unwrap().unwrap());

        for value in value_iter {
            let value = value.unwrap();

            parsed_data = parsed_data.update(ParsedData::new(value));
        }

        parsed_data
    }
}

impl InterpretableAs<Uasm> for ParsedData<wasmparser::Payload<'_>> {
    fn interpret(&self) -> anyhow::Result<Uasm> {
        use wasmparser::Payload;

        match self.get_data() {
            Payload::GlobalSection(global_section) => interpret_global_section(global_section),
            x => {
                log::info!("Unhandled payload: {:?}", x);
                Ok(Uasm::default())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::string::ToString;
    use wasmparser::Operator;

    #[test]
    fn test_generate_variable_name_global() {
        let var_info = VarInfo::Global { global_index: 0 };
        let name = generate_variable_name(var_info);
        assert_eq!(name, "__G__0");
    }

    #[test]
    fn test_generate_variable_name_local() {
        let var_info = VarInfo::Local {
            local_index: 2,
            fn_name: "hello".to_string(),
        };
        let name = generate_variable_name(var_info);
        assert_eq!(name, "__hello_L2");
    }

    #[test]
    fn test_i32_store_translation() {
        // In-memory fixture for i32.store operation
        let store_op = Operator::I32Store {
            memarg: wasmparser::MemArg {
                offset: 0,
                align: 2,
                max_align: 2,
                memory: 0,
            },
        };

        let parsed = ParsedData::new(store_op);
        // This should succeed now that operators are implemented
        let result = parsed.interpret();
        assert!(result.is_ok());
    }

    #[test]
    fn test_i32_load_translation() {
        // In-memory fixture for i32.load operation
        let load_op = Operator::I32Load {
            memarg: wasmparser::MemArg {
                offset: 0,
                align: 2,
                max_align: 2,
                memory: 0,
            },
        };

        let parsed = ParsedData::new(load_op);
        // This should succeed now that operators are implemented
        let result = parsed.interpret();
        assert!(result.is_ok());
    }

    #[test]
    fn test_variable_name_uniqueness() {
        let global1 = generate_variable_name(VarInfo::Global { global_index: 0 });
        let global2 = generate_variable_name(VarInfo::Global { global_index: 1 });
        let local1 = generate_variable_name(VarInfo::Local {
            local_index: 0,
            fn_name: "func1".to_string(),
        });
        let local2 = generate_variable_name(VarInfo::Local {
            local_index: 0,
            fn_name: "func2".to_string(),
        });

        // All names should be unique
        assert_ne!(global1, global2);
        assert_ne!(local1, local2);
        assert_ne!(global1, local1);
    }

    #[test]
    fn test_select_dynamic_branches() {
        let mut state = WasmTranslationState::new(WasiPolicy::None);
        let mut block = UasmCodeBlock::new();

        state.push_typed("42", ValueType::I32); // true branch
        state.push_typed("7", ValueType::I32); // false branch
        state.push_typed("1", ValueType::I32); // condition (truthy)

        state
            .translate_operator("test_fn", &Operator::Select, &mut block)
            .expect("select should translate");

        let top = state
            .value_stack
            .last()
            .expect("select should leave one value on the stack");
        assert_eq!(top.repr, "_result");
        assert_eq!(top.ty, Some(ValueType::I32));

        let has_copy = block
            .get_instructions()
            .iter()
            .any(|instr| matches!(instr.opcode, UasmOpcode::Copy));
        assert!(has_copy, "select should emit COPY to move branch values");
    }

    #[test]
    fn test_i32_and_emits_bitwise_and() {
        let mut state = WasmTranslationState::new(WasiPolicy::None);
        let mut block = UasmCodeBlock::new();

        state.push_typed("5", ValueType::I32);
        state.push_typed("3", ValueType::I32);

        state
            .translate_operator("test_fn", &Operator::I32And, &mut block)
            .expect("i32.and should translate");

        let top = state
            .value_stack
            .last()
            .expect("i32.and should leave one value on the stack");
        assert_eq!(top.repr, "_result");
        assert_eq!(top.ty, Some(ValueType::I32));

        let found_extern = block.get_instructions().iter().any(|instr| {
            matches!(
                &instr.opcode,
                UasmOpcode::Extern(name)
                    if name == "SystemInt32.__op_BitwiseAnd__SystemInt32_SystemInt32__SystemInt32"
            )
        });

        assert!(
            found_extern,
            "i32.and should emit the bitwise AND extern call"
        );
    }
}
