//! Builds one function of the intermediate representation, block by block.

use crate::diagnostic::Position;
use crate::ir::{
    Block, BlockId, Ending, Function, Instruction, Local, LocalId, Operand, Operation, Type,
};
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};

/// A block that can be a destination before its code is written. It becomes a
/// `BlockId` at the end, when the order of the blocks is known.
pub type Label = BlockId;

pub struct Builder<'a> {
    /// How much more the whole program can grow.
    room: &'a Cell<usize>,
    pub locals: Vec<Local>,
    /// The block being written. `None` after code that never continues, and
    /// then everything is dropped until a block that can be reached.
    open: Option<(Label, Vec<Instruction>)>,
    done: Vec<(Label, Block)>,
    labels: usize,
    /// Labels that some block already goes to.
    reached: BTreeSet<Label>,
}

impl<'a> Builder<'a> {
    pub fn new(room: &'a Cell<usize>) -> Self {
        Self {
            room,
            locals: Vec::new(),
            open: Some((BlockId(0), Vec::new())),
            done: Vec::new(),
            labels: 1,
            reached: BTreeSet::new(),
        }
    }

    fn grow(&self, size: usize) {
        self.room.set(self.room.get().saturating_sub(size));
    }

    pub fn has_room(&self) -> bool {
        self.room.get() > 0
    }

    pub fn is_reachable(&self) -> bool {
        self.open.is_some()
    }

    pub fn local(&mut self, name: Option<&str>, ty: Type) -> LocalId {
        self.grow(1);
        self.locals.push(Local {
            name: name.map(str::to_string),
            ty,
        });
        LocalId(self.locals.len() - 1)
    }

    /// Copies a local to a new one, which later changes to the first keep.
    pub fn apart(&mut self, local: LocalId) -> LocalId {
        let ty = self
            .locals
            .get(local.0)
            .map_or(Type::Bool, |local| local.ty);
        let copy = self.local(None, ty);
        self.assign(copy, self.read(local));
        copy
    }

    /// Reads a local in the way that its type asks for.
    pub fn read(&self, local: LocalId) -> Operand {
        let found = self.locals.get(local.0);
        if found.is_some_and(|local| local.ty.owns_memory()) {
            Operand::Copy(local)
        } else {
            Operand::Local(local)
        }
    }

    pub fn label(&mut self) -> Label {
        self.labels += 1;
        BlockId(self.labels - 1)
    }

    pub fn emit(
        &mut self,
        target: Option<LocalId>,
        operation: Operation,
        position: Option<Position>,
    ) {
        self.grow(match &operation {
            Operation::Call { args: values, .. }
            | Operation::List { items: values, .. }
            | Operation::Record { fields: values, .. }
            | Operation::Case { fields: values, .. } => values.len() + 1,
            _ => 1,
        });
        if let Some((_, instructions)) = &mut self.open {
            instructions.push(Instruction {
                target,
                operation,
                position,
            });
        }
    }

    pub fn assign(&mut self, target: LocalId, value: Operand) {
        self.emit(Some(target), Operation::Use(value), None);
    }

    /// Ends the open block. What comes next needs `begin`.
    pub fn end(&mut self, ending: Ending) {
        let Some((label, instructions)) = self.open.take() else {
            return;
        };
        self.reached.extend(ending.destinations());
        let block = Block {
            instructions,
            ending,
        };
        self.done.push((label, block));
    }

    pub fn goto(&mut self, next: Label) {
        self.end(Ending::Goto(next));
    }

    /// Starts writing a block, if anything goes to it. All that goes to it from
    /// above must be written before, and only a loop goes back to it.
    pub fn begin(&mut self, label: Label) {
        self.open = self.reached.contains(&label).then(|| (label, Vec::new()));
    }

    /// Gives the function, or `None` if a block goes to one never written.
    pub fn finish(self, name: String, params: usize, result: Option<Type>) -> Option<Function> {
        let order: BTreeMap<Label, BlockId> = self
            .done
            .iter()
            .enumerate()
            .map(|(at, (label, _))| (*label, BlockId(at)))
            .collect();
        let mut blocks = Vec::new();
        for (_, mut block) in self.done {
            match &mut block.ending {
                Ending::Goto(next) => *next = *order.get(next)?,
                Ending::If {
                    then, otherwise, ..
                } => {
                    *then = *order.get(then)?;
                    *otherwise = *order.get(otherwise)?;
                }
                Ending::Return(_) => {}
            }
            blocks.push(block);
        }
        Some(Function {
            name,
            params,
            result,
            locals: self.locals,
            blocks,
        })
    }
}
