//! Confirms that the intermediate representation makes sense before a back end
//! receives it. A failure here is a mistake of the compiler, and stopping is
//! better than running a wrong program.

use super::{
    Block, BlockId, Ending, Function, Instruction, LocalId, Operand, Operation, Program, Type,
    UnaryOperator,
};
use std::collections::{BTreeMap, BTreeSet};

/// Why a function cannot be trusted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Broken {
    pub function: String,
    pub reason: String,
}

type Result<T> = std::result::Result<T, String>;

pub fn verify(program: &Program) -> std::result::Result<(), Broken> {
    let mut functions = BTreeMap::new();
    for function in &program.functions {
        if functions.insert(function.name.as_str(), function).is_some() {
            return Err(broken(function, "its name is used twice".to_string()));
        }
    }
    for function in &program.functions {
        let verifier = Verifier {
            function,
            functions: &functions,
        };
        verifier
            .function()
            .map_err(|reason| broken(function, reason))?;
    }
    Ok(())
}

fn broken(function: &Function, reason: String) -> Broken {
    Broken {
        function: function.name.clone(),
        reason,
    }
}

struct Verifier<'a> {
    function: &'a Function,
    functions: &'a BTreeMap<&'a str, &'a Function>,
}

impl Verifier<'_> {
    fn function(&self) -> Result<()> {
        if self.function.params > self.function.locals.len() {
            return Err("a parameter has no local".to_string());
        }
        if self.function.blocks.is_empty() {
            return Err("it has no blocks".to_string());
        }
        for block in &self.function.blocks {
            for instruction in &block.instructions {
                self.instruction(instruction)
                    .map_err(|reason| format!("{reason} in `{instruction}`"))?;
            }
            self.ending(&block.ending)
                .map_err(|reason| format!("{reason} in `{}`", block.ending))?;
        }
        self.values_before_reads()
    }

    fn instruction(&self, instruction: &Instruction) -> Result<()> {
        let found = self.operation(&instruction.operation)?;
        let target = instruction.target.map(|local| self.local(local));
        if target.transpose()? != found {
            return Err("the result does not fit its place".to_string());
        }
        if can_stop(&instruction.operation, found) && instruction.position.is_none() {
            return Err("there is no position for its error".to_string());
        }
        Ok(())
    }

    /// Gives the type of the result, or `None` if there is no result.
    fn operation(&self, operation: &Operation) -> Result<Option<Type>> {
        match operation {
            Operation::Use(value) => self.operand(*value).map(Some),
            Operation::Unary(operator, value) => {
                let ty = self.operand(*value)?;
                let is_right = (ty == Type::Bool) == (*operator == UnaryOperator::Not);
                agree(is_right)?;
                Ok(Some(ty))
            }
            Operation::Binary(operator, left, right) => {
                let ty = self.operand(*left)?;
                agree(ty == self.operand(*right)?)?;
                if operator.is_arithmetic() {
                    agree(ty != Type::Bool)?;
                    return Ok(Some(ty));
                }
                agree(ty != Type::Bool || operator.is_equality())?;
                Ok(Some(Type::Bool))
            }
            Operation::Call { function, args } => {
                let Some(called) = self.functions.get(function.as_str()) else {
                    return Err("there is no such function".to_string());
                };
                agree(args.len() == called.params)?;
                for (arg, param) in args.iter().zip(&called.locals) {
                    agree(self.operand(*arg)? == param.ty)?;
                }
                Ok(called.result)
            }
        }
    }

    fn ending(&self, ending: &Ending) -> Result<()> {
        match ending {
            Ending::Goto(next) => self.block(*next),
            Ending::If {
                condition,
                then,
                otherwise,
            } => {
                agree(self.operand(*condition)? == Type::Bool)?;
                self.block(*then)?;
                self.block(*otherwise)
            }
            Ending::Return(value) => {
                let found = value.map(|value| self.operand(value)).transpose()?;
                agree(found == self.function.result)
            }
        }
    }

    fn block(&self, id: BlockId) -> Result<()> {
        if id.0 < self.function.blocks.len() {
            return Ok(());
        }
        Err(format!("there is no {id}"))
    }

    fn operand(&self, operand: Operand) -> Result<Type> {
        match operand {
            Operand::Local(id) => self.local(id),
            Operand::Int(_) => Ok(Type::Int),
            Operand::Float(_) => Ok(Type::Float),
            Operand::Bool(_) => Ok(Type::Bool),
        }
    }

    fn local(&self, id: LocalId) -> Result<Type> {
        let local = self.function.locals.get(id.0);
        local
            .map(|local| local.ty)
            .ok_or_else(|| format!("there is no {id}"))
    }

    /// Confirms that every path to a read goes through an assignment.
    fn values_before_reads(&self) -> Result<()> {
        let blocks = &self.function.blocks;
        let mut origins: Vec<Vec<usize>> = vec![Vec::new(); blocks.len()];
        let mut needed: BTreeMap<LocalId, Vec<usize>> = BTreeMap::new();
        let mut assigned: BTreeMap<LocalId, Vec<usize>> = BTreeMap::new();
        for (at, block) in blocks.iter().enumerate() {
            for next in block.ending.destinations() {
                if let Some(origins) = origins.get_mut(next.0) {
                    origins.push(at);
                }
            }
            let usage = Usage::of(block);
            for local in usage.needs {
                needed.entry(local).or_default().push(at);
            }
            for local in usage.assigns {
                assigned.entry(local).or_default().push(at);
            }
        }
        needed.retain(|local, _| local.0 >= self.function.params);
        let needed: Vec<(LocalId, Vec<usize>)> = needed.into_iter().collect();
        // One bit for each local, so that long functions stay fast to verify.
        for group in needed.chunks(64) {
            let mut assigns = vec![0_u64; blocks.len()];
            for (bit, (local, _)) in group.iter().enumerate() {
                for at in assigned.get(local).into_iter().flatten() {
                    if let Some(assigns) = assigns.get_mut(*at) {
                        *assigns |= 1 << bit;
                    }
                }
            }
            let ready = ready_at_start(&origins, &assigns);
            for (bit, (local, readers)) in group.iter().enumerate() {
                let is_ready = |at: &usize| ready.get(*at).is_some_and(|r| r & (1 << bit) != 0);
                if !readers.iter().all(is_ready) {
                    return Err(format!("{local} is read before it has a value"));
                }
            }
        }
        Ok(())
    }
}

/// Finds which locals have a value on every path to the start of each block. It
/// begins with all of them, and removes those that some path does not assign.
fn ready_at_start(origins: &[Vec<usize>], assigns: &[u64]) -> Vec<u64> {
    let mut ready = vec![u64::MAX; origins.len()];
    if let Some(entry) = ready.first_mut() {
        *entry = 0;
    }
    let mut changed = true;
    while changed {
        changed = false;
        for (at, origins) in origins.iter().enumerate() {
            let at_end = |from: &usize| {
                let start = ready.get(*from).copied().unwrap_or_default();
                start | assigns.get(*from).copied().unwrap_or_default()
            };
            let found = origins
                .iter()
                .map(at_end)
                .fold(u64::MAX, |all, one| all & one);
            if let Some(ready) = ready.get_mut(at) {
                let kept = *ready & found;
                changed |= kept != *ready;
                *ready = kept;
            }
        }
    }
    ready
}

/// What a block does with the locals.
#[derive(Default)]
struct Usage {
    /// Read before the block itself assigns them.
    needs: BTreeSet<LocalId>,
    assigns: BTreeSet<LocalId>,
}

impl Usage {
    fn of(block: &Block) -> Self {
        let mut usage = Self::default();
        for instruction in &block.instructions {
            match &instruction.operation {
                Operation::Use(value) | Operation::Unary(_, value) => usage.read(*value),
                Operation::Binary(_, left, right) => {
                    usage.read(*left);
                    usage.read(*right);
                }
                Operation::Call { args, .. } => args.iter().for_each(|arg| usage.read(*arg)),
            }
            usage.assigns.extend(instruction.target);
        }
        match block.ending {
            Ending::If { condition, .. } => usage.read(condition),
            Ending::Return(Some(value)) => usage.read(value),
            Ending::Goto(_) | Ending::Return(None) => {}
        }
        usage
    }

    fn read(&mut self, operand: Operand) {
        if let Operand::Local(local) = operand {
            if !self.assigns.contains(&local) {
                self.needs.insert(local);
            }
        }
    }
}

fn agree(types_agree: bool) -> Result<()> {
    if types_agree {
        return Ok(());
    }
    Err("the types do not agree".to_string())
}

/// Whether the operation can end the program with an error of its own.
fn can_stop(operation: &Operation, result: Option<Type>) -> bool {
    let is_arithmetic = match operation {
        Operation::Unary(operator, _) => *operator == UnaryOperator::Negate,
        Operation::Binary(operator, ..) => operator.is_arithmetic(),
        Operation::Use(_) | Operation::Call { .. } => false,
    };
    is_arithmetic && result == Some(Type::Int)
}
