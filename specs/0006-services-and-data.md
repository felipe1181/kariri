# 0006. Services and data

**Status:** Draft\
**Activities:** 1.12 and 3.1 to 3.9

## Problem

Every service repeats validation, routes, database access and error handling. That repetition costs tokens and is where security failures appear.

## Behavior

1. `api` creates routes. Parameters come from the path, the query or the JSON body, and are validated against their types before the code runs.
2. `table` describes a Postgres table. The compiler writes the migration for each change.
3. `find`, `insert`, `where`, `sort`, `take` and `delete` become SQL with parameters.
4. A failure handed over with `?` becomes an HTTP error.
5. The compiler writes the OpenAPI description of every route.
6. `unique` on a column refuses a repeated value. `atomic` makes several reads and writes happen together or not at all.
7. `kariri.toml` holds the settings, limits and permissions.

## Errors

| Situation | Answer |
| --- | --- |
| Invalid field | 400, with the field and the rule |
| Access refused | 401 or 403 |
| Not found | 404 |
| Repeated value in a `unique` column | 409 |
| Above the load limit | 503 |
| Internal failure | 500, with an identifier and no detail |

## Safety and limits

- Text from outside never becomes part of an SQL command.
- Size, time, connections and memory have limits by default.
- `Secret` does not appear in logs, JSON or errors.
- The HTTP client refuses internal addresses when the address came from a user, including after a redirect.
- A migration that deletes data needs explicit confirmation.

## Done when

- [ ] `examples/tickets.kri` answers its three routes against a real Postgres, with `triage` replaced by a mock.
- [ ] Throughput reaches 80% of an equivalent service in Rust.
- [ ] Two simultaneous requests cannot break a rule written inside `atomic`.
- [ ] Memory does not grow in 24 hours under load.
- [ ] At twice the supported load, the service refuses the excess and does not crash.
- [ ] There is a test for each rule in Safety and limits.

## Open questions

- How does `auth name` receive the request and return who is calling?
- Who applies a migration in production?
