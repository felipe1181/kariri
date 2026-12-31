//! Confirms that the intermediate representation makes sense before a back end
//! receives it. A failure here is a mistake of the compiler, and stopping is
//! better than running a wrong program.

use super::{
    BinaryOperator, Block, BlockId, Ending, Function, Instruction, Local, LocalId, Operand,
    Operation, Place, Program, Record, RecordId, Type, UnaryOperator,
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
    for (at, record) in program.records.iter().enumerate() {
        let is_before = |ty| !matches!(ty, Type::Record(RecordId(id)) if id >= at);
        if !record.fields.iter().all(|field| is_before(field.ty)) {
            return Err(Broken {
                function: record.name.clone(),
                reason: "it holds a record that comes later".to_string(),
            });
        }
    }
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
            records: &program.records,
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
    records: &'a [Record],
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
            Operation::Text(_) => Ok(Some(Type::Text)),
            Operation::ToText(value) => {
                let ty = self.operand(*value)?;
                agree(is_number(ty) || ty == Type::Bool)?;
                Ok(Some(Type::Text))
            }
            Operation::Print(value) => {
                let ty = self.operand(*value)?;
                agree(!matches!(ty, Type::Record(_)))?;
                Ok(None)
            }
            Operation::Record { record, fields } => {
                self.each_fits(fields, &self.record(*record)?.fields)?;
                Ok(Some(Type::Record(*record)))
            }
            Operation::Get(place) => self.place(place).map(Some),
            Operation::Set(place, value) => {
                agree(self.place(place)? == self.operand(*value)?)?;
                Ok(None)
            }
            Operation::Unary(operator, value) => {
                let ty = self.operand(*value)?;
                agree(match operator {
                    UnaryOperator::Negate => is_number(ty),
                    UnaryOperator::Not => ty == Type::Bool,
                })?;
                Ok(Some(ty))
            }
            Operation::Binary(operator, left, right) => {
                let ty = self.operand(*left)?;
                agree(ty == self.operand(*right)?)?;
                binary_result(*operator, ty).map(Some)
            }
            Operation::Call { function, args } => {
                let Some(called) = self.functions.get(function.as_str()) else {
                    return Err("there is no such function".to_string());
                };
                self.each_fits(args, called.locals.get(..called.params).unwrap_or_default())?;
                Ok(called.result)
            }
        }
    }

    /// Confirms that there is one value for each slot, with its type.
    fn each_fits(&self, values: &[Operand], slots: &[Local]) -> Result<()> {
        agree(values.len() == slots.len())?;
        for (value, slot) in values.iter().zip(slots) {
            agree(self.operand(*value)? == slot.ty)?;
        }
        Ok(())
    }

    fn record(&self, id: RecordId) -> Result<&Record> {
        let record = self.records.get(id.0);
        record.ok_or_else(|| format!("there is no {id}"))
    }

    fn place(&self, place: &Place) -> Result<Type> {
        let mut ty = self.local(place.local)?;
        for at in &place.path {
            let Type::Record(record) = ty else {
                return Err("only a record has fields".to_string());
            };
            let field = self.record(record)?.fields.get(*at);
            ty = field
                .ok_or_else(|| format!("{record} has no field {at}"))?
                .ty;
        }
        Ok(ty)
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
            Operand::Local(id) | Operand::Copy(id) => {
                let ty = self.local(id)?;
                if ty.owns_memory() == matches!(operand, Operand::Copy(_)) {
                    return Ok(ty);
                }
                Err(format!("{id} is read in the wrong way"))
            }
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
        let flow = Flow::of(&self.function.blocks);
        let is_param = |local: &LocalId| local.0 < self.function.params;
        let needed = flow.needs.keys().copied();
        let needed: Vec<LocalId> = needed.filter(|local| !is_param(local)).collect();
        // One bit for each local, so that long functions stay fast to verify.
        match needed.chunks(64).find_map(|group| flow.missing(group)) {
            Some(local) => Err(format!("{local} is read before it has a value")),
            None => Ok(()),
        }
    }
}

/// How values travel between the blocks of a function.
struct Flow {
    /// For each block, those that go to it.
    origins: Vec<Vec<usize>>,
    /// The blocks that read each local before they assign it.
    needs: BTreeMap<LocalId, Vec<usize>>,
    /// The blocks that assign each local.
    assigns: BTreeMap<LocalId, Vec<usize>>,
}

impl Flow {
    fn of(blocks: &[Block]) -> Self {
        let mut flow = Self {
            origins: vec![Vec::new(); blocks.len()],
            needs: BTreeMap::new(),
            assigns: BTreeMap::new(),
        };
        for (at, block) in blocks.iter().enumerate() {
            for next in block.ending.destinations() {
                if let Some(origins) = flow.origins.get_mut(next.0) {
                    origins.push(at);
                }
            }
            let usage = Usage::of(block);
            for local in usage.needs {
                flow.needs.entry(local).or_default().push(at);
            }
            for local in usage.assigns {
                flow.assigns.entry(local).or_default().push(at);
            }
        }
        flow
    }

    /// Finds a local, of up to 64, that some path reads without a value.
    fn missing(&self, group: &[LocalId]) -> Option<LocalId> {
        let ready = ready_at_start(&self.origins, &self.assigned_bits(group));
        let mut locals = group.iter().enumerate();
        let missing = locals.find(|(bit, local)| {
            let is_ready = |at: &usize| ready.get(*at).is_some_and(|r| r & (1 << bit) != 0);
            let mut readers = self.needs.get(local).into_iter().flatten();
            !readers.all(is_ready)
        });
        missing.map(|(_, local)| *local)
    }

    /// For each block, the locals of the group that it assigns.
    fn assigned_bits(&self, group: &[LocalId]) -> Vec<u64> {
        let mut assigned = vec![0_u64; self.origins.len()];
        for (bit, local) in group.iter().enumerate() {
            for at in self.assigns.get(local).into_iter().flatten() {
                if let Some(assigned) = assigned.get_mut(*at) {
                    *assigned |= 1 << bit;
                }
            }
        }
        assigned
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
                Operation::Text(_) => {}
                Operation::Use(value)
                | Operation::ToText(value)
                | Operation::Print(value)
                | Operation::Unary(_, value) => usage.read(*value),
                Operation::Binary(_, left, right) => {
                    usage.read(*left);
                    usage.read(*right);
                }
                Operation::Call { args: values, .. } | Operation::Record { fields: values, .. } => {
                    values.iter().for_each(|value| usage.read(*value));
                }
                // The other fields need a value too.
                Operation::Get(place) => usage.read(Operand::Copy(place.local)),
                Operation::Set(place, value) => {
                    usage.read(Operand::Copy(place.local));
                    usage.read(*value);
                }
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
        if let Some(local) = operand.local() {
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

/// The type of an operation on two values of a type.
fn binary_result(operator: BinaryOperator, ty: Type) -> Result<Type> {
    if operator.is_arithmetic() {
        let joins = ty == Type::Text && operator == BinaryOperator::Add;
        agree(is_number(ty) || joins)?;
        return Ok(ty);
    }
    let has_order = is_number(ty) || ty == Type::Text;
    agree(has_order || operator.is_equality())?;
    Ok(Type::Bool)
}

fn is_number(ty: Type) -> bool {
    matches!(ty, Type::Int | Type::Float)
}

/// Whether the operation can end the program with an error of its own.
fn can_stop(operation: &Operation, result: Option<Type>) -> bool {
    let is_arithmetic = match operation {
        Operation::Unary(operator, _) => *operator == UnaryOperator::Negate,
        Operation::Binary(operator, ..) => operator.is_arithmetic(),
        Operation::Use(_)
        | Operation::Text(_)
        | Operation::ToText(_)
        | Operation::Print(_)
        | Operation::Record { .. }
        | Operation::Get(_)
        | Operation::Set(..)
        | Operation::Call { .. } => false,
    };
    is_arithmetic && result == Some(Type::Int)
}
