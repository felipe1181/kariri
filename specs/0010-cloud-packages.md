# 0010. Cloud packages

**Status:** Draft\
**Activities:** 5.5 to 5.7

## Problem

A native binary only lowers the bill if it is easy to publish, small and fast to start.

## Behavior

1. `kariri build` creates a package for a container or for Lambda.
2. arm64 is the default target, and x86-64 is an option.
3. The same program runs in both without changes.
4. When it receives the signal to stop, the service finishes current requests within the deadline.

## Errors

A missing setting or secret stops the service at the start, with the name of what is missing. It never appears in the middle of a request.

## Safety and limits

- The container has only the binary and certificates, and does not run as root.
- Releases are signed and state the commit they came from.
- Packages contain no secret.

## Done when

- [ ] Idle memory is up to 15 MB and start time up to 20 ms on arm64, with the method published.
- [ ] A real service runs in production on AWS.
- [ ] Anyone can verify the signature and origin of a release.

## Open questions

- What is the exact form of the command for each package?
