use super::instruction::SkipcondType;

#[derive(Clone, Debug)]
pub enum Statement {
    Initialize { name: Identifier, value: Expr },
    Block(Vec<Statement>),
    WhileLoop { condition: Comparison, body: Box<Statement>, increment: Option<Box<Statement>> },
    Continue,
    Break,
    If { condition: Comparison, body: Box<Statement>, else_branch: Option<Box<Statement>> },
    Print(Expr),
    Function { name: Identifier, parameters: Vec<Identifier>, body: Box<Statement> },
    Return(Option<Expr>),
    Expression(Expr),
}

// may need to add array indexing back when i implement type checking
#[derive(Clone, Debug)]
pub enum Expr {
    Literal(Literal),
    Variable(Identifier),
    Input,
    Call { name: Identifier, arguments: Vec<Expr> },
    Unary { operation: UnaryOperation, expr: Box<Expr> },
    Binary { left: Box<Expr>, operation: BinaryOperation, right: Box<Expr> },
    Assign { target: Box<Expr>, value: Box<Expr> },
}

#[derive(Clone, Debug)]
pub enum UnaryOperation {
    Negate,
    Dereference,
}

#[derive(Clone, Debug)]
pub enum BinaryOperation {
    Plus,
    Minus,
}

#[derive(Clone, Debug)]
pub struct Comparison {
    pub(crate) left: Expr,
    pub(crate) comparison_operator: ComparisonOperator,
    pub(crate) right: Expr,
}

impl Comparison {
    pub fn normalize(&self) -> (Expr, SkipcondType, bool) {  // convert to a comparison with 0, bool represents if the comparison is inverted (for <= and >=)
        let (skipcond_type, inverted) = match self.comparison_operator {
            ComparisonOperator::Eq => (SkipcondType::EqualToZero, false),
            ComparisonOperator::Ne => (SkipcondType::EqualToZero, true),
            ComparisonOperator::Lt => (SkipcondType::LessThanZero, false),
            ComparisonOperator::Gt => (SkipcondType::GreaterThanZero, false),
            ComparisonOperator::LtEq => (SkipcondType::GreaterThanZero, true),
            ComparisonOperator::GtEq => (SkipcondType::LessThanZero, true),
        };
        let expr = Expr::Binary { left: Box::new(self.left.clone()), operation: BinaryOperation::Minus, right: Box::new(self.right.clone()) };

        return (expr, skipcond_type, inverted);
    }
}

#[derive(Clone, Debug)]
pub(crate) enum ComparisonOperator {
    Eq,
    Ne,
    Lt,
    Gt,
    LtEq,
    GtEq,
}

#[derive(Clone, Debug)]
pub enum Literal {
    Array(Vec<Expr>),
    // String(String),
    Char(char),
    Integer(i16),
}

impl TryFrom<Literal> for i16 {
    type Error = String;

    fn try_from(value: Literal) -> Result<Self, Self::Error> {
        match value {
            Literal::Array(_) => Err("Cannot convert array literal to u16".into()),
            Literal::Char(char) => Ok(char as i16),
            Literal::Integer(int) =>  Ok(int),
        }
    }
}

#[derive(Clone, Eq, PartialEq, Hash, Debug)]
pub struct Identifier(pub String);

impl Identifier {
    pub fn new(name: impl Into<String>) -> Identifier {
        Identifier(name.into())
    }
}
