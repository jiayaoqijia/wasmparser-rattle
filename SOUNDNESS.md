# Scope of verification

The contracts use AnTT lists of natural numbers to model byte slices. The implementation runs on x86-64
Linux. The target assumptions include a 64-bit address space. The proofs rely on Rattle's checker,
compiler, standard library contracts and the target's execution assumptions. See the
[compiler threat model](https://github.com/anthropics/rattle/blob/3237c1496bb7566637d2bacf51c67d8c984d4e56/rattle/docs/THREAT_MODEL.md).

## Specification map

1. [Binary values](https://webassembly.github.io/spec/core/binary/values.html) motivate
   [read32](wasm_binary/specs/Lib.antt). Groups have weights 1, 128, 16384, 2097152 and 268435456.
   For signed values ending before byte five, the model extends the sign to 32 bits. The fifth byte accepts
   0 through 15 for unsigned values, or 0 through 7 and 120 through 127 for signed values. A successful read
   advances one through five bytes and stays within the supplied slice.
2. [Binary modules](https://webassembly.github.io/spec/core/binary/modules.html) motivate
   [event and next](wasmparser/specs/Lib.antt). The parser state records the phase, remaining function count
   and remaining byte budget. The exact contract covers both state and event. A body event removes one
   expected function and accounts for its length prefix and body bytes. A code section can finish only
   when the count and budget both reach zero. The payload range always lies within the input.
3. [Instruction encodings](https://webassembly.github.io/spec/core/binary/instructions.html) motivate the
   selected operator decoder. A successful read advances past the instruction. In
   [the i32 checker](operators/specs/Lib.antt) all values share one type, so stack height suffices.
   The loop invariant ties the remaining instruction stream and stack height to the initial decision and
   bounds the height by the byte cursor. Each iteration consumes at least one byte or returns.
4. [Module validation](validation/specs/Lib.antt) checks a restricted grammar. Index zero always denotes
   the one supported function type. Each encoded body is checked inside its own slice. The loop tracks
   the remaining bodies and requires the entire vector to be consumed.

5. [64-bit integers](wide/specs/Lib.antt) have at most ten groups. The last group contributes bit 63.
   Unsigned values admit 0 or 1 in that byte. Signed values admit 0 or 127. The
   [borrowed cursor](binary_reader/specs/Lib.antt) preserves its slice throughout and changes its position
   only on a successful read. The memory reader interprets flags, limits and the optional page size.
6. [UTF-8](names/specs/Lib.antt) is a state machine with a remaining byte count and lower and upper
   continuation bounds. In particular, E0, ED, F0 and F4 have narrower second-byte ranges. An incomplete
   sequence at end of input fails. [Entry readers](section_reader/specs/Lib.antt) check lengths and
   return half-open ranges. Their contracts include progress and upper bounds for successful reads.
7. [Module parsing](module_reader/specs/Lib.antt) wraps the envelope state with a section rank, a pending
   function count and an optional pending data count. It inspects the prefix before parsing the envelope,
   so a truncated length-prefixed code item waits for more data before comparing budgets. The state
   transition commits a candidate only after checking the section. Separate clauses cover range bounds,
   failure atomicity, function/code count agreement, body accounting and the end checks.
8. [Declarations](declarations/specs/Lib.antt) resolve function type indices against the all-i32 type
   table. Export names are compared as byte lists. Each vector loop relates the remaining fuel, byte
   cursor, unprocessed count and accumulated entries to the original decision. Fuel comes from the
   input slice so no loop trusts an arbitrary declared count for its termination.
9. [Structured control](control/specs/Lib.antt) tracks the number of i32 operands above a frame's base,
   a flag for unreachable code and a stack of enclosing frames. A branch to a loop requires its zero
   parameters, while a branch to a block or if requires the result count. Conditional branches consume
   the condition and restore branch operands for fallthrough. An unreachable frame can satisfy a pop
   from an empty local stack. Extra known values still have to match the ending height. Calls consult
   the function table. The direct block-type subset admits only empty and single i32 results.
10. [The extended validator](module_validation/specs/Lib.antt) consumes module parser events in order.
    It tracks signature tables, the first unprocessed function body and the unread suffix. Imported
    functions contribute entries without requiring bodies. Every defined function requires one body.
    The final decision checks that all functions have been accounted for and no bytes remain.
11. [Type size](type_budget/specs/Lib.antt) starts with a cost of one, folds over imported signatures
    and charges each exported function's signature in the same running total. The charge contract
    gives both the exact successful sum and a lower bound of 1,000,000 for any rejected sum. The
    export loop uses the resolved signature at each exported index. Internal function declarations
    contribute only if exported. The model follows the function-only subset of the upstream type-size
    rule, without any claim about other external kinds.
12. [Scalar instructions](scalar_ops/specs/Lib.antt) use direct scalar and empty block types or
    nonnegative s33 indices. The latter use unsigned u32 decoding with the final sign bit clear.
    The decoder proves progress, an upper bound and disjoint type tags. Float constants use little-endian
    words. Their bits survive unchanged, including all NaN encodings. No floating-point math executes.
13. [Scalar signatures](scalar_tables/specs/Lib.antt) retain the order of parameter and result types.
    Each function stores an index into that table. The projection to counts feeds the same type-size
    calculation as the i32 profile. Local expansion includes the parameters in its 50,000 limit.
    Even a group declaring zero locals must have a supported type.
14. [Scalar stack operations](scalar_stack/specs/Lib.antt) consume signatures in reverse and push results
    in declaration order. A pop checks compatibility with the expected type. Zero represents a
    polymorphic operand. Only an unreachable frame can supply one on underflow. An untyped select
    preserves a known type paired with a polymorphic operand. Typed select pushes the declared type.
15. [Scalar control](scalar_control/specs/Lib.antt) suspends the parent's values while the block is active.
    A child starts reachable with its declared parameters. Both arms of an if begin with those types.
    An omitted else requires identical parameter and result types. Conditional branches restore the
    destination types on the fallthrough path. Loop destinations use parameters, other labels use results.
    The [scalar module validator](scalar_validation/specs/Lib.antt) checks each body against its signature
    and requires every declared body and the entire module to be consumed. The standalone control and
    stack routines assume the caller supplies the relevant tables and well-formed type bytes. Their
    functional contracts still describe results on arbitrary inputs.

16. [Memory instruction decoding](core_ops/specs/Lib.antt) distinguishes offsets, target indices,
    alignment exponents, and the 0xfc subopcode and its arguments. The raw reader supports the pinned
    Rust reader's enabled memory and array flags. Bit 4 denotes ordering and is invalid for plain scalar
    operations. Bit 5 selects an array, bit 6 a memory. They cannot be combined. The array tag is retained
    in the alignment field. Memory validation rejects it because the tagged value exceeds every scalar
    maximum alignment. Successful reads advance within bounds. The borrowed cursor commits only on success.
17. [Stack effects](core_effects/specs/Lib.antt) check the selected memory's address type, alignment
    and offset width. Loads consume an address and push the value type. Stores consume the value and then
    the address. memory.copy requires a length of the narrower address type. memory.init uses two i32
    operands above its destination address. The extended body checker uses the existing scalar transitions
    for all other supported instructions. Neither checker reads or writes actual linear memory.
18. [Storage declarations](storage/specs/Lib.antt) check address widths, default page limits, shared
    maxima, scalar global types and constant expressions. Initializers refer only to earlier immutable
    globals. Each iteration advances or rejects the expression. The segment reader checks its memory and
    typed offset and bounds the byte range within the section. [Section loops](storage_sections/specs/Lib.antt)
    append definitions after imported entries and check the final count and byte cursor. Only new entries
    are validated. The module checker supplies the checked imported prefix.
19. [Mixed external declarations](core_externals/specs/Lib.antt) resolve each index space separately.
    The one-unit charge for a global or memory is proved for arbitrary input costs. Function costs use the
    earlier two-plus-arity rule. Export names are checked across kinds. [The core checker](core_validation/specs/Lib.antt)
    combines the module parser, declaration tables, effective-size accounting and extended body checker.
    A missing data count acts as zero for memory.init and data.drop. The module parser separately checks
    the declared count if present, including at end of input.
20. [Table declarations](fun_tables/specs/Lib.antt) check the address type, limits and supported
    nullable references. [Element segments](elements/specs/Lib.antt) use the checked global initializer
    for active offsets and traverse each index or expression with a decreasing count. Successful reads
    place the item interval within the supplied slice. They make no assertion about table contents.
    For function-index vectors the returned reference byte is 112. Upstream can distinguish non-null
    function references. The supported destination tables admit nullable references only.
21. [Instruction decoding](table_ops/specs/Lib.antt) extends the core tuple with branch targets. Each
    successful immediate read advances. The branch-vector length agrees with its declared count and
    is bounded by 7,654,321. Resolving the [branch labels](branch_table/specs/Lib.antt) checks their
    arity and operand suffix independently. Missing values at an unreachable base remain polymorphic.
22. [Table stack effects](table_stack/specs/Lib.antt) distinguish table and function type indices.
    Copy checks matching element types and uses the narrower index type for the length. Initialization
    has i32 source and length even for a 64-bit destination. [Control](table_control/specs/Lib.antt)
    delegates unaffected instructions to the same scalar and memory steps used by the earlier profiles.
23. [Mixed declarations](table_externals/specs/Lib.antt) track table imports independently. The
    [table validator](table_validation/specs/Lib.antt) checks each definition and supplies its own
    declaration context. Direct body and segment checks assume callers have valid tables. No theorem
    establishes that an indirect target will exist or have a particular dynamic type.

## What the proofs do not establish

The specifications describe this implementation's supported subset. No theorem connects those definitions to
a mechanization of the WebAssembly specification or every behavior of Rust wasmparser. The
[comparison generator](tests/oracle/src/main.rs) and [replay program](tests/vector_test/src/main.rs) are Rust
test infrastructure. Their assertions, the pinned upstream implementation and file handling are outside the
functional proofs. The [example](example/src/main.rt) exercises the API with runtime assertions.
Integer comparisons check upstream acceptance, decoded values and positions. The generator inspects
upstream error messages and offsets to distinguish incomplete and malformed integers. Operator positions
and immediate values come from upstream. The opcode field is the byte at the upstream instruction start.
The original validation cases compare body and module decisions to the upstream module validator. The
[extended oracle](tests/oracle/src/extended.rs) adds module decisions, field reads, independent instructions
and prefix traces. Traces compare event classes and ranges through End, error or a request for more data.
The error text and number of bytes requested are outside the event model. A failed cursor read is atomic
by design even where an upstream reader would have already advanced.

The [scalar generator](tests/oracle/src/scalar.rs) asks the Rust validator to check whole modules.
For opcodes 0x45 through 0xc4, it varies one or two operands and one result over all four scalar types.
Other cases vary call signatures, the condition and operand types of selects, loop labels, indexed
blocks, unreachable code and local counts. The operator comparison covers the supported instruction
encodings. In particular, multi-type select immediates can be parsed by Rust before validation rejects
them. The scalar reader rejects those forms immediately. It checks no control context on its own.

The [storage and instruction oracle](tests/oracle/src/resources.rs) uses the pinned crate's
BinaryReader, OperatorsReader and Validator. The dependency disables the optional features API.
In this configuration the raw reader enables proposal flags even where the default validator rejects
the corresponding semantics. The comparisons distinguish the tagged raw array target from the supported
memory-only checks. They also record two intentional raw typed-select exclusions. Tests cover mixed-width
bulk operations and both sides of the cumulative type charge boundary for globals and memories.

The [table generator](tests/oracle/src/tables.rs) compares upstream module decisions over table and
element encodings, mixed declarations, indirect calls and nested branch tables. Separate records use
the pinned table and element readers on accepted entries. The raw operator tests include truncated
and padded immediates. The wider checker also replays earlier module comparisons. The table cases
exercise matching and mismatching concrete suffixes of partially unreachable multi-result labels.
They also check the static types of all segment modes independently of their runtime lifetime.

No general equivalence under arbitrary rechunking, runtime bound, allocation guarantee or independent audit is claimed.
