# Loop Runner

This programme is written to perform the external looping that is required for
an agentic loop.

The `openaiclient` may be executed like this:

    loop_runner openaiclient 0001 "What is the free memory on the system in MiB?"

The model will likely want to execute some tools and the loop runner will
give the option of allowing re-execution with the appropriate command line
arguments.

