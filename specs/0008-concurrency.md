# 0008. Concurrency

**Status:** Draft\
**Activities:** 5.1 to 5.4

## Problem

Forgotten tasks, data races and one failure that takes everything down are common in services with many users.

## Behavior

1. `list.par(max: 10, x => ...)` runs up to 10 at a time and returns the results in order.
2. A block ends only when all its tasks have ended or been cancelled.
3. An `actor` handles one message at a time. If it fails, it restarts with its initial state.
4. A `queue` stores the message before confirming, and repeats a failed one up to the `retry` limit.
5. `cron` runs once per scheduled time, even with several copies of the service.

## Errors

- When a task in a block fails, the others are cancelled and the failure goes to whoever opened the block.
- A message that used all its attempts is kept aside for inspection.
- An actor that restarts too often stops, and callers receive a failure.

## Safety and limits

- Tasks do not share memory that can change. Actors exchange copies or hand over ownership.
- Every queue has a maximum size. When it is full, whoever sends receives a failure.

## Done when

- [ ] `examples/fetch.kri` and the queue, schedule and actor in `examples/support.kri` work.
- [ ] A test ends the process in the middle of a message, and the message is not lost.
- [ ] A test proves that one actor's failure does not affect the others.
- [ ] No task remains after its block ends.

## Open questions

- Are queues stored in Postgres in the first version?
- A repeated message can run twice. How does the program avoid a double effect?
