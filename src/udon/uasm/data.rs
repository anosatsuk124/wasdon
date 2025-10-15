use ::alloc::borrow::Cow;
use ::alloc::{
    string::{String, ToString},
    vec::Vec,
};
use alloc::format;
use hashbrown::HashMap;

use crate::core::Units;

/// the whole data structure of Udon Assembly
#[derive(Debug, Default)]
pub struct Uasm {
    /// the data section of Udon Assembly
    pub data_section: Option<UasmDataSection>,
    /// the code section of Udon Assembly
    pub code_section: Option<UasmCodeSection>,
}

impl ToString for Uasm {
    fn to_string(&self) -> String {
        let mut code = String::new();

        if let Some(data_section) = &self.data_section {
            code.push_str(".data_start\n");
            code.push_str(&data_section.to_string());
            code.push_str(".data_end\n");
        }

        if let Some(code_section) = &self.code_section {
            code.push_str("\n.code_start\n");
            code.push_str(&code_section.to_string());
            code.push_str(".code_end\n");
        }

        code
    }
}

impl Uasm {
    pub fn new(
        data_section: Option<UasmDataSection>,
        code_section: Option<UasmCodeSection>,
    ) -> Uasm {
        Uasm {
            data_section,
            code_section,
        }
    }

    pub fn set_data_section(&mut self, data_section: UasmDataSection) {
        self.data_section = Some(data_section);
    }

    pub fn set_code_section(&mut self, code_section: UasmCodeSection) {
        self.code_section = Some(code_section);
    }
}

/// the code section of Udon Assembly
#[derive(Debug)]
pub enum UasmCodeSection {
    /// the code section with export
    Export(UasmCode),
    /// the code section without export
    NoExport(UasmCode),
}

impl ToString for UasmCodeSection {
    fn to_string(&self) -> String {
        match self {
            UasmCodeSection::Export(code_section) => {
                let mut code = String::new();
                let entries: Vec<_> = code_section.iter_ordered().collect();
                let total = entries.len();
                for (i, (label, block, exported)) in entries.into_iter().enumerate() {
                    let label_str = label.to_string();
                    if exported {
                        code.push_str("  .export ");
                        code.push_str(&label_str);
                        code.push_str("\n");
                    }
                    code.push_str("  ");
                    code.push_str(&label_str);
                    code.push_str(":\n");
                    code.push_str(&block.to_string());
                    if i + 1 < total {
                        code.push_str("\n");
                    }
                }

                code
            }
            UasmCodeSection::NoExport(code_section) => {
                let mut code = String::new();
                let entries: Vec<_> = code_section.iter_ordered().collect();
                let total = entries.len();
                for (i, (label, block, _exported)) in entries.into_iter().enumerate() {
                    let label_str = label.to_string();
                    code.push_str("  ");
                    code.push_str(&label_str);
                    code.push_str(":\n");
                    code.push_str(&block.to_string());
                    if i + 1 < total {
                        code.push_str("\n");
                    }
                }

                code
            }
        }
    }
}

/// the map of code labels and their code blocks
#[derive(Debug, Default)]
pub struct UasmCode {
    blocks: HashMap<UasmCodeLabel, UasmCodeEntry>,
    order: Vec<UasmCodeLabel>, // Track insertion order
}

impl UasmCode {
    pub fn new() -> UasmCode {
        UasmCode {
            blocks: HashMap::new(),
            order: Vec::new(),
        }
    }

    /// insert a code block with a label
    pub fn set_block_with_label(
        &mut self,
        label: UasmCodeLabel,
        block: UasmCodeBlock,
        exported: bool,
    ) {
        if !self.blocks.contains_key(&label) {
            self.order.push(label.clone());
        }
        self.blocks
            .insert(label, UasmCodeEntry::new(block, exported));
    }

    pub fn get_block_with_label(&self, label: &UasmCodeLabel) -> Option<&UasmCodeBlock> {
        self.blocks.get(label).map(|entry| &entry.block)
    }

    pub fn get_block_with_label_mut(
        &mut self,
        label: &UasmCodeLabel,
    ) -> Option<&mut UasmCodeBlock> {
        self.blocks.get_mut(label).map(|entry| &mut entry.block)
    }

    pub fn iter_ordered(&self) -> impl Iterator<Item = (&UasmCodeLabel, &UasmCodeBlock, bool)> {
        self.order.iter().filter_map(move |label| {
            self.blocks
                .get(label)
                .map(|entry| (label, &entry.block, entry.exported))
        })
    }
}

/// the label of a code block
#[derive(Debug, Hash, PartialEq, Eq, Clone)]
pub struct UasmCodeLabel(String);

impl ToString for UasmCodeLabel {
    fn to_string(&self) -> String {
        self.0.clone()
    }
}

impl UasmCodeLabel {
    pub fn new(label: Cow<'_, str>) -> UasmCodeLabel {
        UasmCodeLabel(label.into_owned())
    }
}

/// the code block of a code section
#[derive(Debug, Clone)]
pub struct UasmCodeBlock {
    instructions: Vec<UasmInstruction>,
}

impl ToString for UasmCodeBlock {
    fn to_string(&self) -> String {
        let mut code = String::new();

        for instruction in self.instructions.iter() {
            match &instruction.opcode {
                UasmOpcode::Label(label) => {
                    code.push_str(&label.to_string());
                    code.push_str(":\n");
                }
                _ => {
                    code.push_str("    "); // 4 spaces indentation
                    code.push_str(&instruction.to_string());
                    code.push_str("\n");
                }
            }
        }

        code
    }
}

impl UasmCodeBlock {
    pub fn new() -> UasmCodeBlock {
        UasmCodeBlock {
            instructions: Vec::new(),
        }
    }

    pub fn push_instruction(&mut self, instruction: &UasmInstruction) {
        self.instructions.push(instruction.clone());
    }

    pub fn get_instructions(&self) -> &Vec<UasmInstruction> {
        &self.instructions
    }
}

impl From<Units<UasmInstruction>> for UasmCodeBlock {
    fn from(units: Units<UasmInstruction>) -> UasmCodeBlock {
        let mut block = UasmCodeBlock::new();

        for unit in units.iter() {
            let instruction = unit;
            block.push_instruction(instruction);
        }

        block
    }
}

/// Udon Assembly instruction
#[derive(Debug, Clone)]
pub struct UasmInstruction {
    pub opcode: UasmOpcode,
}

impl ToString for UasmInstruction {
    fn to_string(&self) -> String {
        self.opcode.to_string()
    }
}

impl UasmInstruction {
    pub fn new(opcode: UasmOpcode) -> UasmInstruction {
        UasmInstruction { opcode }
    }
}

/// Udon Assembly opcode
#[derive(Debug, Clone)]
pub enum UasmOpcode {
    Nop,
    Push(UasmVarName),
    Pop,
    Label(UasmCodeLabel),
    Jump(UasmCodeLabel),
    JumpIfFalse(UasmCodeLabel),
    JumpIndirect(UasmVarName),
    Copy,
    Extern(String),
    /// NOTE: I don't know what this really do.
    Annotation,
}

impl ToString for UasmOpcode {
    fn to_string(&self) -> String {
        match self {
            &UasmOpcode::Nop => "NOP".to_string(),
            &UasmOpcode::Push(ref var_name) => format!("PUSH, {}", var_name.to_string()),
            &UasmOpcode::Pop => "POP".to_string(),
            &UasmOpcode::Label(ref label) => format!("{}:", label.to_string()),
            &UasmOpcode::Jump(ref label) => format!("JUMP, {}", label.to_string()),
            &UasmOpcode::JumpIfFalse(ref label) => format!("JUMP_IF_FALSE, {}", label.to_string()),
            &UasmOpcode::JumpIndirect(ref var_name) => {
                format!("JUMP_INDIRECT, {}", var_name.to_string())
            }
            &UasmOpcode::Copy => "COPY".to_string(),
            &UasmOpcode::Extern(ref name) => format!(r#"EXTERN, "{}""#, name),
            &UasmOpcode::Annotation => unreachable!(),
        }
    }
}

/// the data section of Udon Assembly
#[derive(Debug, Default)]
pub struct UasmDataSection {
    data: Vec<UasmData>,
}

impl ToString for UasmDataSection {
    fn to_string(&self) -> String {
        let mut code = String::new();
        for data in self.data.iter() {
            // Add attribute if present (e.g., .export)
            let attr_str = data.attribute.to_string();
            if !attr_str.is_empty() {
                code.push_str(&format!("  {}\n", attr_str));
            }

            // Format: "  name: type, init_value\n"
            code.push_str("  ");
            code.push_str(&data.variable.name.to_string());
            code.push_str(": ");
            code.push_str(&data.variable.ty.to_string());

            if let Some(init_val) = &data.variable.init_value {
                code.push_str(", ");
                code.push_str(&init_val.to_string());
            }

            code.push_str("\n");
        }

        code
    }
}

impl UasmDataSection {
    pub fn new() -> UasmDataSection {
        UasmDataSection { data: Vec::new() }
    }

    pub fn push_data(&mut self, data: &UasmData) {
        self.data.push(data.clone());
    }

    pub fn get_data(&self) -> &Vec<UasmData> {
        &self.data
    }
}

/// the data section of Udon Assembly
#[derive(Debug, Clone)]
pub struct UasmData {
    pub attribute: UasmDataAttribute,
    pub variable: UasmVariable,
}

impl UasmData {
    pub fn set_attribute(&mut self, attribute: UasmDataAttribute) {
        self.attribute = attribute;
    }

    pub fn set_variable(&mut self, variable: UasmVariable) {
        self.variable = variable;
    }
}

/// the variables of a data section
#[derive(Debug, Clone)]
pub struct UasmVariable {
    pub name: UasmVarName,
    pub ty: UasmType,
    pub init_value: Option<UasmInitValue>,
}

impl UasmVariable {
    pub fn new(name: UasmVarName, ty: UasmType) -> Self {
        UasmVariable {
            name,
            ty,
            init_value: None,
        }
    }

    pub fn with_init_value(name: UasmVarName, ty: UasmType, init_value: UasmInitValue) -> Self {
        UasmVariable {
            name,
            ty,
            init_value: Some(init_value),
        }
    }
}

/// Initialization value for a variable
#[derive(Debug, Clone)]
pub enum UasmInitValue {
    Null,
    Int32(i32),
    Int64(i64),
    Single(f32),
    Double(f64),
    String(String),
}

impl ToString for UasmInitValue {
    fn to_string(&self) -> String {
        match self {
            UasmInitValue::Null => "null".to_string(),
            UasmInitValue::Int32(v) => v.to_string(),
            UasmInitValue::Int64(v) => v.to_string(),
            UasmInitValue::Single(v) => v.to_string(),
            UasmInitValue::Double(v) => v.to_string(),
            UasmInitValue::String(v) => format!("\"{}\"", v),
        }
    }
}

/// the name of a variable
#[derive(Debug, Clone)]
pub struct UasmVarName(String);

impl ToString for UasmVarName {
    fn to_string(&self) -> String {
        self.0.clone()
    }
}

impl UasmVarName {
    pub fn new(name: Cow<'_, str>) -> UasmVarName {
        UasmVarName(name.into_owned())
    }
}

/// the typped value of a variable
#[derive(Debug, Clone)]
pub enum UasmType {
    Int32,
    Int64,
    Single,
    Double,
    String,
    ObjectArray,
    Object,
}

impl ToString for UasmType {
    fn to_string(&self) -> String {
        match self {
            &UasmType::Int32 => "%SystemInt32",
            &UasmType::Int64 => "%SystemInt64",
            &UasmType::Single => "%SystemSingle",
            &UasmType::Double => "$SystemDouble",
            &UasmType::String => "%SystemString",
            &UasmType::ObjectArray => "%SystemObjectArray",
            &UasmType::Object => "%SystemObject",
        }
        .to_string()
    }
}

impl TryFrom<wasmparser::ValType> for UasmType {
    type Error = anyhow::Error;
    fn try_from(value: wasmparser::ValType) -> Result<Self, Self::Error> {
        use wasmparser::ValType;

        #[allow(unreachable_patterns)]
        let ty = match value {
            ValType::I32 => UasmType::Int32,
            ValType::I64 => UasmType::Int64,
            ValType::F32 => UasmType::Single,
            ValType::F64 => UasmType::Double,
            ValType::FuncRef | ValType::ExternRef => UasmType::Object,
            ValType::V128 => anyhow::bail!("Unsupported type: {:?}", value), // TODO: Support V128
            _ => anyhow::bail!("Unsupported type: {:?}", value),
        };

        Ok(ty)
    }
}

/// the attributes of a data section
#[derive(Debug, Default, Clone)]
pub enum UasmDataAttribute {
    /// the data section with no attribute
    #[default]
    None,
    /// the data section with export
    Export,
    /// the data section without export
    Sync(UasmDataAttributeSync),
}

impl ToString for UasmDataAttribute {
    fn to_string(&self) -> String {
        match self {
            &UasmDataAttribute::None => "",
            &UasmDataAttribute::Export => ".export",
            // TODO: Support Sync
            &UasmDataAttribute::Sync(ref sync) => todo!(),
        }
        .to_string()
    }
}

/// the variation of a sync attribute
#[derive(Debug, Default, Clone)]
pub enum UasmDataAttributeSync {
    #[default]
    None,
    Linear,
    Smooth,
}

impl ToString for UasmDataAttributeSync {
    fn to_string(&self) -> String {
        match self {
            &UasmDataAttributeSync::None => "none",
            &UasmDataAttributeSync::Linear => "linear",
            &UasmDataAttributeSync::Smooth => "smooth",
        }
        .to_string()
    }
}
#[derive(Debug, Clone)]
struct UasmCodeEntry {
    block: UasmCodeBlock,
    exported: bool,
}

impl UasmCodeEntry {
    fn new(block: UasmCodeBlock, exported: bool) -> Self {
        Self { block, exported }
    }
}
