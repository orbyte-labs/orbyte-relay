# Orbyte Relay product scope

Relay is a desktop workspace for a developer who wants to understand, change and test a local repository without creating an Orbyte account. The developer controls the working folder, model and final decisions.

## Desktop workflows

| Goal | Path | Evidence |
| --- | --- | --- |
| Understand a project | Open a folder, select Plan, mention an entry point | Inspect the read request and response |
| Repair a bug | Select Agent, describe the failure, review replacement text | Changes records each accepted edit |
| Validate | Download the sandbox image and enable commands, run a test, inspect its exit status | Command details include stdout and stderr up to the cap |
| Recover | Reopen a thread, fork for another solution or review undo | Stale file checks prevent restoring over ordinary intervening edits |
| Work offline | Use Files, local commands or a preconfigured loopback model | No Orbyte backend or sign-in |

Each session belongs to one folder. Provider and model choices persist with the next task. A fork copies history, including old file observations. It does not isolate code. Command permission resets when changing threads. Separate windows can run concurrently in distinct roots. Each agent has independent approval, pause and cancellation state. Saved threads allow follow-up requests after restart.

## Product boundaries

The application targets software development. The first milestone prioritizes file inspection, planning, bounded edits and verification. See [roadmap](ROADMAP.md) for the larger catalogue. Users should always be able to tell whether a model is remote, whether a tool ran, and which actions still require a decision.
