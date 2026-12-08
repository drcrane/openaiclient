# OpenAI Client

This client was written to investigate the possibility of using
Azure OpenAI service with the *function call* options.

At present it does not do much with *function calls* it will
allow a conversation between a user and the AI whilst maintaining
context in a very simple manner.

## Getting Started

These tests worked quite well with Qwen 3.8 27B, Gemma 4 12B and
Inkling-2-Mini. All these models have the ability to call tools and in the
case of Qwen does not hesitate to call them in parallel.

## Compiling

Missing dependencies will be downloaded by cargo.

    cargo build --profile=dev

Build release version:

    cargo build --profile=release

## Configuring

Most OpenAI compatible API endpoints should work well with this programme.
Azure seems to have some specific requirements but the last time I checked
was some time ago. If possible an instance of `llama.cpp` (local or remote)
should be configured:

```sh
export AZURE_API_KEY=
export AZURE_API_BASE=
export AZURE_API_VERSION=
```

Or:

```sh
export OAICOMPAT_API_KEY=
export OAICOMPAT_API_BASE=
export OAICOMPAT_MODEL_NAME=
```

***IMPORTANT***: `OAICOMPAT_MODEL_NAME` will be overridden by
the value of `model` in the `chat.json` file.

## Typical Workflow

Here is a typical workflow with a sufficiently capable model. It is intended
to perform some simple tasks related to reading files to answer the question.

Beginning query:

    Please read the contents of `test1.txt` and `test2.txt`. If they both
    exist and contain some text then say `1` if there were any problems then
    respond with `-1`.

The call should terminate after the model requests that some tools be called.
The call should terminate with 2 / ToolCallPending.

    openaiclient 0099 @above_text.txt

Since there are two tool calls the next run will execute first call.

If the return code is `2` there is a pending tool call and so to let the
harness execute whatever the call is:

    openaiclient 0099 --role tool

If the return code is `1` then the tool call was executed and there are no
further tool calls pending. The harness may be executed with no arguments:

    openaiclient 0099

The looping control programme will hopefully make this easier.

## Running Tests

    cargo test -- --test-threads=1 --nocapture

## Talking to AI with Client

Each message is sent to OpenAI instance in a JSON object (see the
API documentation or the testing interface).

The history of the chat (to maintain context during a
conversation with the AI agent) is stored in a JSON file
located (by default in `chats/`) make sure this directory
exists before executing the application (though the presence
and permissions will be checked before calling the API so that
an API call is not wasted. See `openai::ChatContext::new_chat`.

    mkdir chats/

To execute the application with Cargo:

    cargo run -- --write-req-resp 0001 "What is the most efficient way to search through a sorted list?"

To execute the application directly (release version):

    target/release/openaiclient --write-req-resp 0001 "<as above>"

Chats are stored in the `chats/` directory, after the first
message the file `0001.json` should be created containing the
question and the response from GPT. The `--write-req-resp`
option will save the data sent in `last_request.json` and
`last_response.json` which will be created in the current
directory.

Then provide a follow up question from a text file:

    echo "Please provide some proof." >> followup.txt
    cargo run -- 0001 @followup.txt

Or from stdin:

    echo "Should we use a different sorting algorithm?" \
        | cargo run -- 0001 -

## Executing Commands and Getting Results

Tools must be specified in the JSON requests sent to GPT. The `datafunc/`
directory contains a possible test chat template and can be used like this:

    openaiclient --config-dir datafunc/ 1001 "How does the logic for determining the validity of the widget in rinmein.c work?"

At this point there should be a `tool_calls` array in the `assistant`
response:

    {
      "role": "assistant",
      "content": "I'll analyze the logic for determining widget validity in rinmein.c. Let me first examine the file to understand how widget validation works.\n\n",
      "tool_calls": [
        {
          "id": "82FUUHJP2cD5vMHeMMFzkyg4XrvEcT5h",
          "type": "function",
          "function": {
            "name": "read_file",
            "arguments": "{\"path\":\"rinmein.c\",\"show_line_numbers\":true}"
          }
        }
      ]
    }

To respond to the model one may send the tool response back with the `@`
or `-` functionality.

    openaiclient --role tool --name read 1001 @rinmein.c
    cat rinmein.c | openaiclient --role rool --name read -

The response sent back to the model will contain the content of the file
supplied:

    {
      "role": "tool",
      "content": "#include <stdio.h>\n\nint main(int argc, char *argv[]) {\n...",
      "name": "read_file",
      "tool_call_id": "82FUUHJP2cD5vMHeMMFzkyg4XrvEcT5h"
    },

The AI will use `tools` to perform tasks on the local computer, listing
files, compiling code etc. There are tools already implemented and if the
function name matches an implemented tool the tool can be executed by the
client:

    openaiclient 1001 --role tool

The above command will execute the tool and then perform an API request
with the results of the function call included. To add the results of the
function call to the chat but not actually perform the API request the
`--no-network` option may be supplied:

    openaiclient --no-network 1001 --role tool

## Templating

It is expected that the usage of this client will depend quite heavily on
templating, as such the functionality is present in the helper. A sample
programme is available that demonstrates the process:

    templaterunner testdata/TEMPLATE.md REPLACED_CONTENT testdata/TEMPLATE_CONTENT.md

See the `.md` files that are present in the `testdata` directory for more
detail.

## Tools and Tool Testing

    tooltester write '{"path":"test.txt","content":"# This is a README.md File\n\nThe project is not going very well, I want to find someone to save it!\n\n## Finally, Some Testing\n\nlorem ipsom anyone?\n"}'
    tooltester edit '{"path":"test.txt","oldString":"project is not going","newString":"project is going","replaceAll":false}'
    tooltester read '{"path":"test.txt","offset":1,"limit":100}'
    tooltester write '{"path":"test1.txt","content":"content1\n"}{"path":"test2.txt","content":"content2\n"}'

## Using a Multi-Modal Model

This is a fancy way of saying that the model can be provided with an image
and then do stuff with it. For this example the `Qwen3.6 Q8_0` model is used
and the prompt asks the model to identify various things in the image.

    openaiclient 0024 @testdata/LLM_MM_TEST_1.jpg "Describe the contents of this picture?"

## TODO List

* Integrate the `tmux` tool allowing the LLM access to a terminal session

See ***Control Mode*** on [tmux wiki](https://github.com/tmux/tmux/wiki/Control-Mode)

## Compiling `llama.cpp`

Most development on this programme was performed with `llama.cpp` using local
models on a machine that requires ROCm.

## Known Working

This was compiled and working with:

    rustc 1.71.1 (eb26296b5 2023-08-03) (Alpine Linux)

Alpine Linux release 3.18.6

## References

* [Mistral AI Tokenizer](https://mistralai.github.io/mistral-common/usage/tokenizers/)
* [openinterpreter on Azure](https://docs.openinterpreter.com/language-model-setup/hosted-models/azure)
* [litellm](https://github.com/BerriAI/litellm)
* [Error Handling](https://www.youtube.com/watch?v=UgIQo__luHw)
* [reqwest in Rust](https://www.youtube.com/watch?v=dYVJQ-KQpdc)
* [Using ChatGPT functions with Azure](https://learn.microsoft.com/en-us/azure/ai-services/openai/how-to/function-calling)
* [XDG Base Directory](https://wiki.archlinux.org/title/XDG_Base_Directory)
* [Function Calling with cURL](https://community.openai.com/t/trying-to-curl-the-response-to-a-tool-call/624919/4)

