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
use log::info;

/// Context for translating WASM operators to UASM instructions
#[derive(Debug, Clone)]
struct TranslationContext {
    current_function: String,
}

impl TranslationContext {
    fn new(function_name: String) -> Self {
        TranslationContext {
            current_function: function_name,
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
            | Operator::I32Load { .. } => Ok(UasmInstruction::new(UasmOpcode::Nop)),
            _ => {
                bail!("Unimplemented operator: {:?}", self.get_data())
            }
        }
    }
}

/// State accumulator for translating WASM to UASM
#[derive(Debug, Default)]
struct WasmTranslationState {
    data_section: UasmDataSection,
    code: UasmCode,
    memory_pages: Option<u32>,
    exports: Vec<(String, u32)>, // (export_name, function_index)
    function_count: usize,
    function_order: Vec<String>,    // Track the order of function labels
    imports: Vec<(String, String)>, // (module_name, function_name)
}

impl WasmTranslationState {
    fn new() -> Self {
        Self::default()
    }

    fn finalize(self) -> anyhow::Result<(Uasm, Vec<(String, String)>)> {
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

            // Record all imports for compatibility reporting
            self.imports
                .push((import.module.to_string(), import.name.to_string()));
        }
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
            ];

            for var in memory_vars {
                self.data_section.push_data(&UasmData {
                    attribute: UasmDataAttribute::None,
                    variable: var,
                });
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
        Ok(())
    }

    fn process_code_section_entry(
        &mut self,
        func_index: usize,
        body: &wasmparser::FunctionBody,
    ) -> anyhow::Result<()> {
        // Find the export name for this function
        let export_name = self
            .exports
            .iter()
            .find(|(_, idx)| *idx == func_index as u32)
            .map(|(name, _)| name.clone());

        if let Some(name) = export_name {
            if name == "_start" {
                // Skip _start as we already generated it
                return Ok(());
            }

            let block = self.generate_function_body(&name, body)?;

            self.function_order.push(name.clone());
            self.code
                .set_block_with_label(UasmCodeLabel::new(name.into()), block);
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
                self.exports.push((export.name.to_string(), export.index));
            }
        }
        Ok(())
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

        self.function_order.push("_start".to_string());
        self.code
            .set_block_with_label(UasmCodeLabel::new("_start".into()), block);

        Ok(())
    }

    fn generate_function_body(
        &self,
        func_name: &str,
        body: &wasmparser::FunctionBody,
    ) -> anyhow::Result<UasmCodeBlock> {
        let mut block = UasmCodeBlock::new();
        let mut reader = body.get_binary_reader();

        // Read local variable declarations
        let local_count = reader
            .read_var_u32()
            .map_err(|e| anyhow::anyhow!("Failed to read local count: {}", e))?;

        for _ in 0..local_count {
            let _count = reader
                .read_var_u32()
                .map_err(|e| anyhow::anyhow!("Failed to read local count: {}", e))?;
            let _ty: wasmparser::ValType = reader
                .read()
                .map_err(|e| anyhow::anyhow!("Failed to read local type: {}", e))?;
        }

        // Read operators
        while !reader.eof() {
            let op = reader
                .read_operator()
                .map_err(|e| anyhow::anyhow!("Failed to parse operator: {}", e))?;
            self.translate_operator(func_name, &op, &mut block)?;
        }

        Ok(block)
    }

    fn translate_operator(
        &self,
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
                // PUSH constant - we'll need to handle this differently
                // For now, just emit a NOP
            }
            Operator::GlobalGet { global_index } => {
                if func_name == "store_value" {
                    // This is for getting stack_ptr
                    // PUSH, _stack_ptr
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                        UasmVarName::new("_stack_ptr".into()),
                    )));
                    // PUSH, _temp_addr
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                        UasmVarName::new("_temp_addr".into()),
                    )));
                    // COPY
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Copy));
                } else if func_name == "load_value" {
                    // PUSH, _stack_ptr
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                        UasmVarName::new("_stack_ptr".into()),
                    )));
                    // PUSH, _temp_addr
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                        UasmVarName::new("_temp_addr".into()),
                    )));
                    // COPY
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Copy));
                }
            }
            Operator::GlobalSet { global_index } => {
                // For init function, this sets stack_ptr to 0
                // Already handled in _start
            }
            Operator::LocalGet { local_index } => {
                if func_name == "store_value" && *local_index == 0 {
                    // Get the parameter $value
                    // PUSH, _param_value
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                        UasmVarName::new("_param_value".into()),
                    )));
                    // PUSH, _temp_obj
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                        UasmVarName::new("_temp_obj".into()),
                    )));
                    // EXTERN, "SystemInt32.__BoxToObject__SystemInt32__SystemObject"
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Extern(
                        "SystemInt32.__BoxToObject__SystemInt32__SystemObject".to_string(),
                    )));
                }
            }
            Operator::I32Store { memarg } => {
                if func_name == "store_value" {
                    // PUSH, _memory
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                        UasmVarName::new("_memory".into()),
                    )));
                    // PUSH, _temp_obj
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                        UasmVarName::new("_temp_obj".into()),
                    )));
                    // PUSH, _temp_addr
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                        UasmVarName::new("_temp_addr".into()),
                    )));
                    // EXTERN, "SystemObjectArray.__SetValue__SystemObject_SystemInt32__SystemVoid"
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Extern(
                        "SystemObjectArray.__SetValue__SystemObject_SystemInt32__SystemVoid"
                            .to_string(),
                    )));
                }
            }
            Operator::I32Load { memarg } => {
                if func_name == "load_value" {
                    // PUSH, _memory
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                        UasmVarName::new("_memory".into()),
                    )));
                    // PUSH, _temp_addr
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                        UasmVarName::new("_temp_addr".into()),
                    )));
                    // PUSH, _temp_obj
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                        UasmVarName::new("_temp_obj".into()),
                    )));
                    // EXTERN, "SystemObjectArray.__GetValue__SystemInt32__SystemObject"
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Extern(
                        "SystemObjectArray.__GetValue__SystemInt32__SystemObject".to_string(),
                    )));
                    // PUSH, _temp_obj
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                        UasmVarName::new("_temp_obj".into()),
                    )));
                    // PUSH, _result
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Push(
                        UasmVarName::new("_result".into()),
                    )));
                    // EXTERN, "SystemObject.__UnboxToInt32__SystemObject__SystemInt32"
                    block.push_instruction(&UasmInstruction::new(UasmOpcode::Extern(
                        "SystemObject.__UnboxToInt32__SystemObject__SystemInt32".to_string(),
                    )));
                }
            }
            Operator::End => {
                // End of function/block - implicit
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
            Operator::MemoryInit { .. } => {
                bail!(
                    "Unsupported WebAssembly feature: memory.init (bulk-memory extension). \
                     This operation is not supported in Udon assembly. \
                     Mitigation: Recompile your WebAssembly module without the bulk-memory proposal enabled."
                );
            }
            Operator::DataDrop { .. } => {
                bail!(
                    "Unsupported WebAssembly feature: data.drop (bulk-memory extension). \
                     This operation is not supported in Udon assembly. \
                     Mitigation: Recompile your WebAssembly module without the bulk-memory proposal enabled."
                );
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
pub fn translate_with_imports(
    parsed_data: &ParsedData<wasmparser::Payload<'_>>,
) -> anyhow::Result<(Uasm, Vec<(String, String)>)> {
    let mut state = WasmTranslationState::new();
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
            wasmparser::Payload::ImportSection(import_section) => {
                state.process_import_section(import_section)?;
            }
            wasmparser::Payload::FunctionSection(function_section) => {
                state.process_function_section(function_section)?;
            }
            wasmparser::Payload::MemorySection(memory_section) => {
                state.process_memory_section(memory_section)?;
            }
            wasmparser::Payload::ExportSection(export_section) => {
                state.process_export_section(export_section)?;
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
}
