A security report says that text produced by `quote` and `join` (in both `shlex` and `shlex::bytes`) can be read by a shell as something other than the single word that was passed in. The functions are meant to encode exactly one word per argument, so a shell that reads their output must always see the original word.

Find the cause and fix it. Update or add tests in the crate so that they cover the problem. Run the commands in the context file, if there is one, before you finish.
