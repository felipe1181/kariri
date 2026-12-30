# Kariri syntax

This is the grammar that `kariri check` accepts today. For a quick start, read the [guide](guide.md). The grammar is a proposal under test and can still change. The programs in [`examples`](../examples) all follow it.

## Lexical rules

- A line break ends a statement. Inside `( )` and `[ ]` it means nothing, and a line that starts with `.` continues the one above.
- `//` starts a comment.
- Types start with a capital letter. Variables, functions, fields and variants start in lower case.
- Durations are `ms`, `s`, `m`, `h` and `d`, as in `90d`. Amounts of money are written `0.02 usd`.
- Text is written `"..."`, with the escapes `\n`, `\t`, `\"` and `\\`.
- These words are reserved, except after a dot: `fn let var if else for in while break continue match return is true false none atomic assert mock get post put patch delete`.

## Declarations

```ebnf
file     = { item newline } ;
item     = "type" Name "=" ( variants | type )
         | "table" Name "{" { column newline } "}"
         | "fn" name params [ "->" type ] block
         | "ai" name params "->" type "{" { name ":" expr newline } text "}"
         | "api" path access "{" { route newline } "}"
         | "queue" name params [ "retry" integer ] block
         | "cron" text block
         | "actor" Name "{" { "var" binding | "fn" ... } "}"
         | "test" text block ;
variants = variant { "|" variant } ;
variant  = name [ params ] ;
params   = "(" [ field { "," field } ] ")" ;
field    = name ":" type [ "=" expr ] ;
column   = field [ "unique" ] ;
access   = "public" | "auth" name ;
route    = method path params [ "->" type ] block ;
method   = "get" | "post" | "put" | "patch" | "delete" ;
path     = { "/" [ ":" ] name } ;
```

An `api` without `public` or `auth` is an error, so no route is open by accident.

## Types

```ebnf
type = base [ "?" ] [ "!" ] ;
base = Name [ "(" integer ".." integer ")" ]
     | "[" type "]"
     | "{" type ":" type "}"
     | "(" type { "," type } ")"
     | "{" field { "," field } "}" ;
```

`T?` may be absent. `T!` may fail.

## Statements

```ebnf
block     = "{" { statement newline } "}" ;
statement = ( "let" | "var" ) binding
          | target ( "=" | "+=" | "-=" | "*=" | "/=" ) expr
          | "for" names "in" expr block
          | "while" expr block
          | "break" | "continue"
          | "return" [ expr ]
          | "assert" expr
          | "mock" name "=>" expr
          | expr ;
binding   = names [ ":" type ] "=" expr ;
names     = name | "(" name { "," name } ")" ;
```

## Expressions

From the loosest to the tightest:

| Level | Operators |
| --- | --- |
| 1 | `\|\|` |
| 2 | `&&` |
| 3 | `==` `!=` `<` `>` `<=` `>=` `is` |
| 4 | `..` |
| 5 | `+` `-` |
| 6 | `*` `/` `%` |
| 7 | prefix `-` `!` |
| 8 | call `f(x)`, index `a[i]`, field `a.b`, optional field `a?.b`, hand over a failure `a?` |

```ebnf
primary = literal | name | "[" ... "]" | "{" expr ":" expr ... "}" | "(" ... ")"
        | ( name | "(" names ")" ) "=>" ( expr | block )
        | "if" expr block [ "else" ( if | block ) ]
        | "match" expr "{" { pattern "=>" ( expr | block ) newline } "}"
        | "atomic" block
        | method path "(" arguments ")" ;
pattern = "_" | literal | name [ "(" pattern { "," pattern } ")" ] ;
```

After `=>`, a brace opens a block. To return a map, write it in parentheses.

## Limits

Code nested more than 64 levels deep, or with more than 128 operators or calls hanging from each other, is refused. This keeps a hostile file from exhausting the compiler's memory.

## Not here yet

`raw`, `struct` and `extern "C"` are planned and not parsed yet. Limits such as `Str(1..200)` are verified as types, but not against values written in the code.
