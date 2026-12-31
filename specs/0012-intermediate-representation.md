# 0012. Intermediate representation

**Status:** In progress\
**Activities:** 2.1, 2.2, 2.16 and 2.21. Activities 2.4 to 2.6 and 2.22 to 2.24 extend it.

## Problem

If the code generator read the syntax tree, it would decide by itself what an operator does, in which order arguments run and when a value is copied. The steps that remove copies, a second back end and the tools that measure cost would each decide it again, and drift apart.

## Behavior

The intermediate representation, or IR, is the program after every such decision is made. A back end only translates it.

### Shape

1. A program is a list of functions. A function has parameters, a result type, locals and blocks.
2. A **local** holds one value of one type, and can be assigned more than once. Variables, parameters and temporary values are all locals.
3. A **block** is a list of instructions that run in order, followed by exactly one ending:

   | Ending | Meaning |
   | --- | --- |
   | `goto b1` | Go to a block |
   | `if %3 goto b2 else b4` | Choose between two blocks |
   | `return %1` | Give the result to the caller |
   | `stop "message"` | End the program with an error. It comes with the first activity that needs it |

4. An instruction does one thing and assigns at most one local. Its operands are locals or constants, never another instruction.
5. Each instruction or ending that can stop the program carries its position in the source.
6. The same source always gives the same IR, and the same text when it is printed.

This function:

```kri
fn sum_to(n: Int) -> Int {
  var total = 0
  for i in 1..n { total += i }
  total
}
```

becomes:

```text
fn sum_to(%0 n: Int) -> Int
  %1 total: Int
  %2 i: Int
  %3: Bool
b0:
  %1 = 0
  %2 = 1
  goto b1
b1:
  %3 = less %2, %0
  if %3 goto b2 else b4
b2:
  %1 = add %1, %2 @3:19
  goto b3
b3:
  %2 = add %2, 1 @3:12
  goto b1
b4:
  return %1
```

### What the checker hands over

7. The parser gives each expression a number. For each number, the checker records the type it found and, for a name, what the name means: a variable, a function, a variant or a table. Lowering, the step that turns the tree into IR, reads this and never infers a type again.
8. The checker accepts a `T` where a `T?` or a `T!` is expected. Lowering writes that conversion as an instruction of its own.

### Meaning of the code

9. Operands and arguments run from left to right, in the order they are written.
10. `&&` and `||` become blocks, so the right side runs only when it is needed.
11. `for` over `a..b` becomes a counter and creates no list. Both ends are evaluated once, before the loop.
12. `for` over a list visits the items it had when the loop started.
13. A function written with `=>` is not a value, so lowering puts its body inside the loop of the method that receives it. `par` is the exception, and belongs to [0008](0008-concurrency.md).
14. The default value of a parameter or field becomes a function of its own, which receives the ones declared before it. A call that leaves the argument out calls it, so `now()` gives the time of each call.

### Types

| Kariri | In the IR | Activity |
| --- | --- | --- |
| `Int` | Signed, 64 bits | 2.2 |
| `Float` | IEEE 754, 64 bits | 2.2 |
| `Bool` | 0 or 1 | 2.2 |
| `Unit` | Nothing: no local has this type | 2.2 |
| `Money` | `Int`, in millionths of a dollar | 2.20 |
| `Duration`, `Time` | `Int`, in microseconds. `Time` counts from 1970 in UTC | 2.20 |
| Text | Own memory. UTF-8 that never changes, so copies can share it | 2.4 |
| Records | Own memory. One place for each field, in the order they are declared | 2.22 |
| Lists | Own memory. The items, in order and all of one type | 2.23 |
| Variants | Own memory. A number that says which case it is, and its values | 2.5 |
| `T?`, `T!` | As variants | 2.24 |

### Arithmetic

15. `add`, `sub`, `mul`, `div`, `rem` and `neg` on `Int` stop the program when the result does not fit. This is part of what they mean, so no back end can leave the check out.
16. `Int` division rounds toward zero, and `%` has the sign of the left side, as in Rust and Go. The smallest `Int` divided by -1 stops, and so does its remainder.
17. `Float` follows IEEE 754: division by zero gives infinity and does not stop.
18. `Money` and `Duration` stop like `Int`. Multiplying or dividing them by a `Float` rounds to the nearest unit, and to the even one when two are equally near. A result that is not a number stops.

### Memory

19. Reading a local that owns memory says `copy` or `move`, as in `print copy %1`. Lowering always writes `copy`, which is correct and slow.
20. A later step, from activity 2.6, turns the last `copy` of a local into `move` and adds a `drop` where an owner ends. Removing copies never changes what a program prints.

### Verification

21. Before a back end receives the IR, a verifier confirms that every block named exists, that every local has a value on all paths before it is read, that the types of each instruction agree, and that each one that can stop has a position.

### Records

22. A program lists its records before its functions, as in `record r0 Point(x: Int, y: Int)`. A record can hold only those listed before it.
23. `r0(1, 2)` builds a record. `get %1.0` copies one field and `set %1.0 = 3` changes it, without a copy of the rest. A path such as `%1.0.2` goes into a record inside another.
24. Two records are equal when each field is. A `Float` that is not a number is different from itself, and so is the record that has it.

### Lists

25. A program lists the type of the items of each kind of list, as in `list l0 [Int]`, after its records. The items can be any record or list, even one that holds this list, so a tree is a record with a list of itself.
26. `l0[1, 2]` builds a list and `l0[1..%2]` one with the numbers of a range. `length %1` counts the items, `push %1, 3` adds one to the end and `add` joins two lists in a new one.
27. A path can go through items: `get %1[%2].0` copies a field of one item, and `set %1[%2].0 = 3` changes it. A position below zero counts from the end, so `-1` is the last. An instruction with an item in its path can stop the program, so it has a position.
28. In an assignment, the positions of the target run first and the value runs after them. Then the item must still exist.
29. Two lists are equal when they have equal items in the same order.

### Variants

30. A type with variants is a record whose first field is the number of the case, as in `record r2 Shape(case: Int) #0 r0 #1 r1`. Each case is a record of its own, with what it holds. The number is the position of the variant in its declaration, from zero.
31. `r2#1(3, 6)` builds a case. In a path, `#1` goes into what the case holds, as in `get %1#1.0`. Only code that has confirmed the number can do this, and lowering is who guarantees it.
32. The number changes only with the whole value, never by itself.
33. `match` tries its lines in order. The checker has confirmed that no value is left out, so the last line asks nothing. The names in a pattern are copies of what the value holds.
34. Two values are equal when they are the same case and hold equal values.

## Errors

- **Something that cannot run yet**, such as `table` before stage 3: `` `table` cannot run yet ``, at its position, with the help "`kariri check` already verifies it". This holds even if nothing uses the declaration. A `type` gives code only for the default values of a record, and `test` blocks are not part of the program.
- **The program is too large:** `the program is too large`, with the help "divide it into smaller programs".
- **A type is too large:** ``the type `Line` is too large``, with the limits below. This includes a type that holds itself outside a list.
- **The verifier refuses the IR:** `the compiler made a mistake in the function sum_to: %3 is read before it has a value`, and a request to report it. The program does not run.

## Safety and limits

- Lowering goes only as deep as the parser allows, so it cannot exhaust the stack.
- Each piece of source is lowered once. A short call can still stand for many default values, so a program has at most 1,000,000 locals, instructions and arguments.
- Records live in the stack. One has at most 1,000 values, with those of the records inside it, and at most 100 records one inside the other. A record that holds itself never fits.
- A type with variants has the values of its largest one, and one more for the number.
- A list is one value of the record that holds it, whatever its length.
- Lowering a program that the checker accepted never crashes the compiler. A case that was forgotten gives the first error above.

## Done when

- [x] Tests compare the IR of functions, numbers, `if` and loops with the expected text.
- [x] A test for each rule of the verifier shows broken IR being refused.
- [x] Every program in `examples/` and every damaged copy the checker accepts gives IR or an error, and never a crash.
- [x] Two runs over the same source give the same text.

## Open questions

- How does an error end only one request and not the whole service? `stop` is a single ending, so the answer changes the back ends and not lowering. To be decided with activity 3.1.
- How does a task that waits for the network become a state machine? To be decided with activity 3.1.
