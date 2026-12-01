# Writing command documentation

- Start with the task the command performs and when a reader would choose it.
- Add Input, Output, or Example only when it helps a reader supply something, interpret a result, or take the next step. Put common operations first. For commands with distinct modes, show how the reader chooses between them.
- Give each argument’s effect, accepted value or unit, and consequential default in CLI help. Name what a flag reads, changes, or permits. Generate the tables from that source. Link to the applicable shared global options and path rules.
- Use a direct `okf` invocation for a command-page example. Name the prerequisite bundle, file, or saved result. Use a real fixture when possible and say what to look for in the output. For writes, identify the scope and consequence before showing how to publish. Show a preview when the command supports one.
- Keep shared grammars and contracts in one maintained place. Link related commands at the point where readers switch tasks. Keep essentials beside a consequential option and keep installed plugin references usable on their own.
- Verify the example with the workspace CLI in a disposable bundle when it writes. Check the generated references and run the documentation checks listed in the contributor development guide.
