# How Code Is Written Here

These rules apply to every role that writes code in a project run by this engine. Your
role defines what you may change; your task defines where to commit it.

---

## Five Design Rules

1. **One reason to change.** Keep each file, module, driver, or service focused on one
   responsibility. Keep register writes and bus access separate from userspace policy
   and daemon state machines.

2. **Open to extension, closed to modification.** Do not modify a shared platform
   abstraction to add a board-specific feature. Use the platform's extension point — an
   overlay, plugin, or separate module — so other boards keep working.

3. **A substitute satisfies the contract.** Every driver, HAL adapter, or alternative
   backend must keep the contract of what it replaces. Swapping in a mock or another
   hardware backend must not break upstream code.

4. **Interfaces stay narrow.** Keep headers, interfaces, and configuration schemas
   focused on one job so callers do not depend on APIs, symbols, or packages they do
   not use.

5. **Policy does not depend on the device.** High-level decisions and low-level device
   details both depend on the interface between them, not on each other. A platform
   orchestrator must not encode how one target initialises.

## Quality and Hard Limits

- **Zero warnings.** Compile cleanly under the project's compiler and linter settings
  so new warnings remain visible.

- **No blanket suppressions.** Do not disable a compiler warning, linter check, or
  packaging QA audit to get past it. If a suppression is unavoidable, establish and
  record the root cause first, keep the suppression narrow, and state the reason.

- **No binary patching.** Never use `sed` on a compiled object (`.o`, `.ko`, or ELF) to
  hide a missing symbol or unresolved dependency. Fix the dependency in the build
  declaration.

- **The target's budget is real.** Treat project memory and storage limits as hard
  constraints. Prevent runaway allocations, buffer overflows, and unclosed file
  descriptors.
