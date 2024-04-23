use std::{cell::RefCell, collections::HashMap, fmt::Display, rc::Rc};

use crate::{ast::*, instruction::*};

// expressions:
//     - convert char to int
//     - convert string and array to u16 pointers and add their contents at the address

pub(crate) struct CodeGen {
    pub(crate) instructions: Vec<Labeled<Instruction>>,
    pub(crate) variables: HashMap<String, i16>,  // variable name -> initialized value (usually 0 unless the variable is initialized to a literal)
    pub(crate) constants: HashMap<i16, String>,  // constant -> label
    pub(crate) defined_functions: HashMap<Identifier, (Vec<Identifier>, Box<Statement>)>,  // function name -> (parameters, body)
    pub(crate) current_function: Option<(String, String)>,
    pub(crate) num_constants: u8,
    pub(crate) arrays: Vec<Vec<Labeled<Instruction>>>,
    pub(crate) num_arrays: u8,
    pub(crate) most_temps_needed_at_once : u8,
    pub(crate) num_temps: u8,  // number of temporary variables currently in use
    pub(crate) num_loops: u8,
    pub(crate) loop_stack: Vec<LoopLabels>,
    pub(crate) num_ifs: u8,
    pub(crate) next_label: Option<Rc<RefCell<String>>>,
}

impl CodeGen {
    pub fn new() -> CodeGen {
        CodeGen {
            instructions: vec![],
            variables: HashMap::new(),
            constants: HashMap::new(),
            defined_functions: HashMap::new(),
            current_function: None,
            num_constants: 0,
            arrays: vec![],
            num_arrays: 0,
            most_temps_needed_at_once: 0,
            num_temps: 0,
            num_loops: 0,
            loop_stack: vec![],
            num_ifs: 0,
            next_label: None,
        }
    }

    pub fn generate_code(mut self, statements: Vec<Statement>) -> Vec<Labeled<Instruction>> {
        for statement in statements {
            self.evaluate_statement(&statement);
        }
        self.add_instruction(Instruction::Halt);

        for temp_num in 0..self.most_temps_needed_at_once {
            self.instructions.push(Instruction::DEC(0).labeled(format!("_Temp{}", temp_num)))
        }

        for (name, (parameters, body)) in self.defined_functions.clone() {
            self.num_temps = 0;
            self.most_temps_needed_at_once = 0;

            let result_name = format!("_{}_result", name.0);
            self.current_function = Some((name.0.clone(), result_name.clone()));
            for parameter in parameters {
                self.instructions.push(Instruction::DEC(0).labeled(parameter.0.clone()));
            }
            self.instructions.push(Instruction::DEC(0).labeled(result_name));  // TODO remove this if the function returns nothing when a type checker is added
            self.instructions.push(Instruction::HEX(0).labeled(name.0.clone()));
            self.evaluate_statement(&body);
            self.add_instruction(Instruction::JumpI(Operand::Label(Rc::new(RefCell::new(name.0.clone())))));

            for temp_num in 0..self.most_temps_needed_at_once {
                self.instructions.push(Instruction::DEC(0).labeled(format!("_{}Temp{}", name.0, temp_num)))
            }
        }

        self.instructions.append(&mut self.variables.into_iter().map(|(name, value)| Instruction::DEC(value).labeled(name)).collect());
        self.instructions.append(&mut self.constants.into_iter().map(|(constant, label)| Instruction::DEC(constant).labeled(label)).collect());
        self.instructions.append(&mut self.arrays.into_iter().flatten().collect());

        return self.instructions
        // .into_iter()
        // .filter(|block| block.content.len() > 0)
        // .map(|block| {
        //     let Labeled { label, content: instructions } = block;
        //     instructions.into_iter()
        //     .map(|instruction| instruction.into())

        // })
        // .collect();
    }

    pub(crate) fn evaluate_statement(&mut self, statement: &Statement) {
        match statement {
            Statement::Initialize { name, value } => {
                'a: {
                    if let Expr::Literal(value) = value {
                        if let Ok(value) = value.clone().try_into() {
                            if self.loop_stack.is_empty() && self.current_function.is_none() {
                                self.variables.insert(name.0.clone(), value);
                                break 'a;
                            }
                        }
                    }
                    self.variables.insert(name.0.clone(), 0);
                    self.evaluate_expression(&value);
                    self.add_instruction(Instruction::Store(Operand::Label(Rc::new(RefCell::new(name.0.clone())))));
                }
            },
            Statement::Block(block_statements) => {
                for block_statement in block_statements {
                    self.evaluate_statement(block_statement)
                }
            },
            Statement::WhileLoop { condition, body, increment } => {
                let mut loop_labels = self.new_loop();
                let (expr, skipcond_type, inverted) = condition.normalize();
                // dbg!(&expr, &skipcond_type, &inverted);
                self.update_next_label(loop_labels.loop_start.clone());
                self.evaluate_expression(&expr);
                self.add_instruction(Instruction::Skipcond(skipcond_type));
                if inverted {
                    self.add_instruction(Instruction::Jump(Operand::Label(loop_labels.loop_cont.clone())));
                    self.add_instruction(Instruction::Jump(Operand::Label(loop_labels.loop_end.clone())));
                } else {
                    self.add_instruction(Instruction::Jump(Operand::Label(loop_labels.loop_end.clone())));
                    self.add_instruction(Instruction::Jump(Operand::Label(loop_labels.loop_cont.clone())));
                }
                // continue must jump to the increment in a for loop instead of the start like in a while loop
                // so we check if the while loop was generated from a for loop based on its body's pattern

                if let None = increment {
                    loop_labels.loop_increment = None;  // while loop so no increment
                }
                self.loop_stack.push(loop_labels.clone());
                self.update_next_label(loop_labels.loop_cont.clone());
                self.evaluate_statement(body);
                if let Some(increment) = increment {
                    self.update_next_label(loop_labels.loop_increment.unwrap());
                    self.evaluate_statement(increment);
                }
                self.add_instruction(Instruction::Jump(Operand::Label(loop_labels.loop_start)));
                self.update_next_label(loop_labels.loop_end.clone());  // TODO for when i add breaks
                self.loop_stack.pop();
            },
            Statement::Continue => {
                if self.loop_stack.is_empty() {
                    panic!("Continue statement outside loop");
                }
                let LoopLabels { loop_start, loop_increment, .. } = self.loop_stack.last().unwrap();
                let continue_label = if let Some(loop_increment) = loop_increment {
                    loop_increment
                } else {
                    loop_start
                };
                self.add_instruction(Instruction::Jump(Operand::Label(continue_label.clone())));
            },
            Statement::Break => {
                if self.loop_stack.is_empty() {
                    panic!("Break statement outside loop");
                }
                let LoopLabels { loop_end, .. } = self.loop_stack.last().unwrap();
                self.add_instruction(Instruction::Jump(Operand::Label(loop_end.clone())));
            },
            Statement::If { condition, body, else_branch } => {
                let (then_branch, mut else_branch_label, if_end) = self.new_if();
                let (expr, skipcond_type, inverted) = condition.normalize();
                self.evaluate_expression(&expr);
                self.add_instruction(Instruction::Skipcond(skipcond_type));
                if let None = else_branch {
                    else_branch_label = if_end.clone();
                }
                if inverted {
                    self.add_instruction(Instruction::Jump(Operand::Label(then_branch.clone())));
                    self.add_instruction(Instruction::Jump(Operand::Label(else_branch_label.clone())));
                } else {
                    self.add_instruction(Instruction::Jump(Operand::Label(else_branch_label.clone())));
                    self.add_instruction(Instruction::Jump(Operand::Label(then_branch.clone())));
                }
                self.update_next_label(then_branch);
                self.evaluate_statement(body);
                self.add_instruction(Instruction::Jump(Operand::Label(if_end.clone())));
                if let Some(else_branch) = else_branch {
                    self.update_next_label(else_branch_label);
                    self.evaluate_statement(else_branch);
                    self.add_instruction(Instruction::Jump(Operand::Label(if_end.clone())));
                }
                self.update_next_label(if_end);
            },
            Statement::Print(expression) => {
                self.evaluate_expression(expression);
                self.add_instruction(Instruction::Output);
            },
            Statement::Function { name, parameters, body } => {
                if let Some(_) = self.defined_functions.insert(name.clone(), (parameters.clone(), body.clone())) {
                    panic!("Function {} is already defined", name.0);
                }
            },
            Statement::Return(expression) => {
                let Some((function_name, result_name)) = self.current_function.clone() else {
                    panic!("Cannot return outside of function body");
                };
                if let Some(expression) = expression {
                    self.evaluate_expression(expression);
                    self.add_instruction(Instruction::Store(Operand::Label(Rc::new(RefCell::new(result_name)))));
                }
                self.add_instruction(Instruction::JumpI(Operand::Label(Rc::new(RefCell::new(function_name)))));
            }
            Statement::Expression(expression) => {
                self.evaluate_expression(expression);
            },
        }
    }

    pub(crate) fn evaluate_expression(&mut self, expression: &Expr) {
        match expression {
            Expr::Literal(value) => {
                let label = self.evaluate_literal(value);
                self.add_instruction(Instruction::Load(Operand::Label(Rc::new(RefCell::new(label)))));
            },
            Expr::Variable(name) => self.add_instruction(Instruction::Load(Operand::Label(Rc::new(RefCell::new(name.0.clone()))))),
            Expr::Input => {
                self.add_instruction(Instruction::Input);
            },
            Expr::Call { name, arguments } => {
                let (parameters, _) = self.defined_functions.get(name).expect(&format!("{} is undefined", name.0)).clone();
                if parameters.len() != arguments.len() {
                    panic!("Argument number mismatch");
                }
                for (parameter, value) in parameters.iter().zip(arguments) {
                    self.evaluate_expression(value);
                    self.instructions.push(Instruction::Store(Operand::Label(Rc::new(RefCell::new(parameter.0.clone())))).into());
                }
                self.instructions.push(Instruction::JnS(Operand::Label(Rc::new(RefCell::new(name.0.clone())))).into());
                self.instructions.push(Instruction::Load(Operand::Label(Rc::new(RefCell::new(format!("_{}_result", name.0.clone()))))).into());
            },
            Expr::Unary { operation, expr } => {
                let (label, used_temp) = if let Expr::Variable(ref name) = **expr {
                    (name.0.clone(), false)
                } else if let Expr::Literal(ref literal) = **expr {
                    (self.evaluate_literal(literal), false)
                } else {
                    self.evaluate_expression(expr);  // evaluate then store in a temporary address
                    (self.save_accumulator_to_temp(), true)
                };
                match operation {
                    UnaryOperation::Negate => {
                        self.add_instruction(Instruction::Clear);
                        self.add_instruction(Instruction::Subt(Operand::Label(Rc::new(RefCell::new(label)))));
                    },
                    UnaryOperation::Dereference => {
                        self.add_instruction(Instruction::LoadI(Operand::Label(Rc::new(RefCell::new(label)))));
                    },
                }
                if used_temp {
                    self.free_temp();
                }
            },
            Expr::Binary { left, operation, right } => {
                let (label, used_temp) = if let Expr::Variable(ref name) = **right {
                    (name.0.clone(), false)
                } else if let Expr::Literal(ref literal) = **right {
                    (self.evaluate_literal(literal), false)
                } else {
                    self.evaluate_expression(right);  // evaluate then store in a temporary address
                    (self.save_accumulator_to_temp(), true)
                };
                self.evaluate_expression(left);
                match operation {
                    BinaryOperation::Plus => self.add_instruction(Instruction::Add(Operand::Label(Rc::new(RefCell::new(label))))),
                    BinaryOperation::Minus => self.add_instruction(Instruction::Subt(Operand::Label(Rc::new(RefCell::new(label)))))
                }
                if used_temp {
                    self.free_temp();
                }
            },
            Expr::Assign { target, value } => {
                match &**target {
                    Expr::Variable(name) => {
                        self.evaluate_expression(&value);
                        self.add_instruction(Instruction::Store(Operand::Label(Rc::new(RefCell::new(name.0.clone())))))
                    },
                    Expr::Unary { operation: UnaryOperation::Dereference, expr } => {
                        let (label, used_temp) = if let Expr::Variable(ref name) = **expr {
                            (name.0.clone(), false)
                        } else if let Expr::Literal(ref literal) = **expr {
                            (self.evaluate_literal(literal), false)
                        } else {
                            self.evaluate_expression(expr);  // evaluate then store in a temporary address
                            (self.save_accumulator_to_temp(), true)
                        };  // TODO find a way to stop repeating this snippet (currently in Statement::Assign, Expr::Unary, Expr::Binary)
                        self.evaluate_expression(&value);
                        self.add_instruction(Instruction::StoreI(Operand::Label(Rc::new(RefCell::new(label)))));
                        if used_temp {
                            self.free_temp();
                        }
                    },
                    expr => panic!("Cannot assign to {:?}", expr),  // would be cool if there was a way to do this with a unique type instead of this
                }
            },
        }
    }

    fn evaluate_literal(&mut self, value: &Literal) -> String {
        let label = match value {
            Literal::Array(array) => {
                assert!(array.len() > 0, "Cannot initialize array with 0 elements");
                let mut array_memory = vec![];
                // initialize array elements and add them to memory vec
                let array_label = self.new_array();
                for (index, element) in array.iter().enumerate() {
                    let element_label = format!("{}_Element{:0>4}", array_label, index);
                    'a: {
                        if let Expr::Literal(element) = element {
                            if let Ok(value) = element.clone().try_into() {
                                if self.loop_stack.is_empty() && self.current_function.is_none() {
                                    array_memory.push(Instruction::DEC(value).labeled(element_label));
                                    break 'a;
                                }
                            }
                        }
                        self.evaluate_expression(element);
                        self.add_instruction(Instruction::Store(Operand::Label(Rc::new(RefCell::new(element_label.clone())))));
                        array_memory.push(Instruction::DEC(0).labeled(element_label));
                    }
                }
                // create pointer
                let array_first_element_label = format!("{}_Element{:0>4}", array_label, 0);
                let array_ptr_label = format!("{}_Ptr", array_label);
                array_memory.push(Instruction::ADR(Operand::Label(Rc::new(RefCell::new(array_first_element_label)))).labeled(array_ptr_label.clone()));
                // add array to memory
                self.arrays.push(array_memory);
                // return pointer label
                array_ptr_label
            },
            value @ (Literal::Char(_) | Literal::Integer(_)) => {
                let value = match value {  // TODO add arrays and strings, maybe using a string/array pool
                    Literal::Char(c) => c.clone() as i16,
                    Literal::Integer(int) => int.clone(),
                    _ => unreachable!(),
                };
                match self.constants.get(&value) {
                    Some(label) => label.clone(),
                    None => self.new_constant(value),
                }
            },
        };
        label
    }

    pub(crate) fn update_next_label(&mut self, label: Rc<RefCell<String>>) {
        if let Some(next_label) = &self.next_label {
            next_label.replace(label.borrow().clone());
        };
        self.next_label = Some(label);
    }

    pub(crate) fn add_instruction(&mut self, instruction: Instruction) {
        match &self.next_label {
            Some(next_label) => self.instructions.push(instruction.labeled(next_label.borrow().clone())),
            None => self.instructions.push(instruction.into()),
        };
        self.next_label = None;
        // self.instructions.push(instruction.labeled(self.next_label.clone().map(|inner| inner.borrow().clone()).unwrap_or("".into())));
        // self.update_next_label(Rc::new(RefCell::new("".into())));
    }

    pub(crate) fn save_accumulator_to_temp(&mut self) -> String {
        let label = format!("_{}Temp{}", self.current_function.clone().map(|(name, _)| name).unwrap_or_default(), self.num_temps);
        self.add_instruction(Instruction::Store(Operand::Label(Rc::new(RefCell::new(label.clone())))));
        self.num_temps += 1;
        return label;
    }

    pub(crate) fn free_temp(&mut self) {
        self.most_temps_needed_at_once = std::cmp::max(self.most_temps_needed_at_once, self.num_temps);
        self.num_temps -= 1;
    }

    pub(crate) fn new_constant(&mut self, value: i16) -> String {
        let label = format!("_Const{}", self.num_constants);
        self.constants.insert(value, label.clone());
        self.num_constants += 1;
        return label;
    }

    pub(crate) fn new_array(&mut self) -> String {
        let label = format!("_Array{}", self.num_arrays);
        self.num_arrays += 1;
        return label;
    }

    pub(crate) fn new_loop(&mut self) -> LoopLabels {
        let loop_start = Rc::new(RefCell::new(format!("_LoopStart{}", self.num_loops)));
        let loop_cont = Rc::new(RefCell::new(format!("_LoopCont{}", self.num_loops)));
        let loop_increment = Some(Rc::new(RefCell::new(format!("_LoopIncrement{}", self.num_loops))));
        let loop_end = Rc::new(RefCell::new(format!("_LoopEnd{}", self.num_loops)));

        self.num_loops += 1;

        return LoopLabels { loop_start, loop_cont, loop_increment, loop_end };
    }

    pub(crate) fn new_if(&mut self) -> (Rc<RefCell<String>>, Rc<RefCell<String>>, Rc<RefCell<String>>) {
        let then_branch = Rc::new(RefCell::new(format!("_Then{}", self.num_ifs)));
        let else_branch = Rc::new(RefCell::new(format!("_Else{}", self.num_ifs)));
        let if_end = Rc::new(RefCell::new(format!("_IfEnd{}", self.num_ifs)));

        self.num_ifs += 1;

        return (then_branch, else_branch, if_end);
    }
}

impl Display for CodeGen {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.instructions.iter().map(|i| format!("{}", i)).collect::<Vec<String>>().join("\n"))
    }
}

#[derive(Clone, Debug)]
pub(crate) struct LoopLabels {
    pub(crate) loop_start: Rc<RefCell<String>>,
    pub(crate) loop_cont: Rc<RefCell<String>>,
    pub(crate) loop_increment: Option<Rc<RefCell<String>>>,
    pub(crate) loop_end: Rc<RefCell<String>>,
}
