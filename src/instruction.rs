use std::{cell::RefCell, fmt::Display, rc::Rc};

#[derive(Clone, Debug)]
pub(crate) enum Instruction {
    Clear,
    Load(Operand),
    LoadI(Operand),
    Store(Operand),
    StoreI(Operand),
    Jump(Operand),
    JumpI(Operand),
    Add(Operand),
    AddI(Operand),
    Subt(Operand),
    Skipcond(SkipcondType),
    JnS(Operand),
    Input,
    Output,
    Halt,

    DEC(i16),
    HEX(u16),
    OCT(u16),
    ADR(Operand),
}

impl Instruction {
    pub fn labeled(self, label: String) -> Labeled<Instruction> {
        Labeled { label: Rc::new(RefCell::new(label)), content: self }
    }
}

impl Display for Instruction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Instruction::Clear => write!(f, "Clear"),
            Instruction::Load(operand) => write!(f, "Load {}", operand),
            Instruction::LoadI(operand) => write!(f, "LoadI {}", operand),
            Instruction::Store(operand) => write!(f, "Store {}", operand),
            Instruction::StoreI(operand) => write!(f, "StoreI {}", operand),
            Instruction::Jump(operand) => write!(f, "Jump {}", operand),
            Instruction::JumpI(operand) => write!(f, "JumpI {}", operand),
            Instruction::Add(operand) => write!(f, "Add {}", operand),
            Instruction::AddI(operand) => write!(f, "AddI {}", operand),
            Instruction::Subt(operand) => write!(f, "Subt {}", operand),
            Instruction::Skipcond(skipcond_type) => write!(f, "Skipcond {}", skipcond_type),
            Instruction::JnS(operand) => write!(f, "JnS {}", operand),
            Instruction::Input => write!(f, "Input"),
            Instruction::Output => write!(f, "Output"),
            Instruction::Halt => write!(f, "Halt"),
            Instruction::DEC(operand) => write!(f, "DEC {}", operand),
            Instruction::HEX(operand) => write!(f, "HEX {:04X}", operand),
            Instruction::OCT(operand) => write!(f, "OCT {:04o}", operand),
            Instruction::ADR(operand) => write!(f, "ADR {}", operand),
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) enum Operand {
    Label(Rc<RefCell<String>>),
    Explicit(u16),  // only 12 bits are used
}

impl Display for Operand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Operand::Label(label) => f.write_str(&*label.borrow()),
            Operand::Explicit(value) => write!(f, "{:04X}", value),
        }
    }
}

#[derive(Clone, Debug)]
pub enum SkipcondType {
    LessThanZero,
    EqualToZero,
    GreaterThanZero
}

impl Display for SkipcondType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SkipcondType::LessThanZero => f.write_str("000"),
            SkipcondType::EqualToZero => f.write_str("400"),
            SkipcondType::GreaterThanZero => f.write_str("800"),
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Labeled<T> {
    pub(crate) label: Rc<RefCell<String>>,
    pub(crate) content: T,
}

impl<T> From<T> for Labeled<T> {
    fn from(value: T) -> Self {
        Labeled { label: Rc::new(RefCell::new("".into())), content: value }
    }
}

impl<T> Display for Labeled<T>
where T: Display {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.label.borrow().is_empty() {
            write!(f, "{}", self.content)
        } else {
            write!(f, "{}, {}", &*self.label.borrow(), self.content)
        }
    }
}
