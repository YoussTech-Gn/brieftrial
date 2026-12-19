# Rule that picks the removed section

Written before the context file existed and before any run. No model has been run for this task.

**Rule.** Among the second-level sections (`## ` headings) of `context/full.md`, the edited condition removes the one with the most lines. A section's lines are its heading line up to the line before the next `## ` heading or the end of the file; blank lines count. A tie goes to the section that appears first in the file.

`scripts/select_section.py` applies this rule and checks that `context/edited.md` equals `context/full.md` with exactly that section removed.

**Why this rule.** It uses no judgment about which section helps with this bug, so the choice cannot be steered toward or away from the task. It picks by size, not by relevance, so it does not answer whether the removed section matters. The contract already says the first experiment tests the harness, not the context file.

**Constraint on authoring.** After the context file was written, the section picked by the rule was recorded in `README.md`. The file was not rewritten to change which section the rule picks.
