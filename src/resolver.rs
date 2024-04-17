use std::collections::HashMap;

use crate::ast::{Comparison, Expr, Identifier, Literal, Statement};

/// Resolves varaibles and functions, ensures variables and functions are declared before they are read and desugars shadowed identifiers (x -> _x0, _x1, _x2, etc.)
pub(crate) struct Resolver {
    scopes: Vec<HashMap<String, usize>>,
    identifier_count: HashMap<String, usize>,
}

impl Resolver {
    pub fn new() -> Resolver {
        Resolver {
            scopes: vec![HashMap::new()],
            identifier_count: HashMap::new(),
        }
    }

    pub fn resolve(mut self, statements: &mut Vec<Statement>) {
        self.resolve_statements(statements);
    }

    fn resolve_statements(&mut self, statements: &mut Vec<Statement>) {
        for statement in statements {
            self.resolve_statement(statement);
        }
    }

    fn resolve_statement(&mut self, statement: &mut Statement) {
        match statement {
            Statement::Initialize { name, value } => {
                self.resolve_expression(value);
                self.resolve_identifier(name);
            },
            Statement::Block(statements) => {
                self.scopes.push(self.scopes.last().unwrap().clone());
                self.resolve_statements(statements);
                self.scopes.pop();
            },
            Statement::WhileLoop { condition, body, increment } => {
                self.resolve_comparison(condition);
                self.resolve_statement(body);
                if let Some(increment) = increment {
                    self.resolve_statement(increment);
                }
            },
            Statement::Continue => {},
            Statement::Break => {},
            Statement::If { condition, body, else_branch } => {
                self.resolve_comparison(condition);
                self.resolve_statement(body);
                if let Some(else_branch) = else_branch {
                    self.resolve_statement(else_branch);
                }
            },
            Statement::Print(expression) => {
                self.resolve_expression(expression);
            },
            Statement::Function { name, parameters, body } => {  // TODO maybe add name mangling for parameters and function names
                self.resolve_identifier(name);
                self.scopes.push(self.scopes.last().unwrap().clone());
                for parameter in parameters {
                    self.resolve_identifier(parameter);
                }
                self.resolve_statement(body);
                self.scopes.pop();
            },
            Statement::Return(expression) => {
                if let Some(expression) = expression {
                    self.resolve_expression(expression);
                }
            },
            Statement::Expression(expression) => {
                self.resolve_expression(expression);
            },
        }
    }

    fn resolve_expression(&mut self, expression: &mut Expr) {
        match expression {
            Expr::Literal(literal) => {
                match literal {
                    Literal::Array(array) => {
                        for element in array {
                            self.resolve_expression(element);
                        }
                    },
                    Literal::Char(_) => {},
                    Literal::Integer(_) => {},
                }
            },
            Expr::Variable(name) => {
                name.0 = format!("_{}{}", name.0, self.scopes.last().unwrap().get(&name.0).expect(&format!("Undefined variable {}", name.0)));
            },
            Expr::Input => {},
            Expr::Call { name, arguments } => {
                name.0 = format!("_{}{}", name.0, self.scopes.last().unwrap().get(&name.0).expect(&format!("Undefined function {}", name.0)));
                for argument in arguments {
                    self.resolve_expression(argument);
                }
            },
            Expr::Unary { expr, .. } => {
                self.resolve_expression(expr);
            },
            Expr::Binary { left, right, .. } => {
                self.resolve_expression(left);
                self.resolve_expression(right);
            },
            Expr::Assign { target, value } => {
                self.resolve_expression(target);
                self.resolve_expression(value);
            },
        }
    }

    fn resolve_comparison(&mut self, comparison: &mut Comparison) {
        self.resolve_expression(&mut comparison.left);
        self.resolve_expression(&mut comparison.right);
    }

    fn resolve_identifier(&mut self, identifier: &mut Identifier) {
        // idrk why but this is also reusing variables that are no longer in scope which is a nice bonus ig
        // (update: its becuase of the *count += 1when accessing self.scopes)
        // (update 2: it might not that simple, so i removed it for now; i might add proper lifetime analysis at some point)
        self.identifier_count.entry(identifier.0.clone()).and_modify(|count| *count += 1).or_insert(0);
        // let count = self.scopes.last_mut().unwrap().entry(identifier.0.clone()).and_modify(|count| *count += 1).or_insert(*self.identifier_count.get(&identifier.0).unwrap());
        self.scopes.last_mut().unwrap().insert(identifier.0.clone(), *self.identifier_count.get(&identifier.0).unwrap());
        let count = self.scopes.last().unwrap().get(&identifier.0).unwrap();
        identifier.0 = format!("_{}{}", identifier.0, count);
    }
}
