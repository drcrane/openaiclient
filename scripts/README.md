# Tool Calling and Near Native Chat

The programme in the root demonstrates token string to number conversion and
calling the model with the result. There is no notion of a template which is
quite important since we want to use this harness with many different models.

`llama.cpp` allows templates to be applied by sending the JSON data to an
endpoint, the result will be a prompt that can be converted into token IDs and
delivered to the model for generation.

These are the URLs:

    /apply-template
    /completion

Scripts:

- `apply-template.sh`
- `completion.sh`: Streaming completion but includes entire JSON payload.
- `process-completion.sh`: Streaming completion that takes the generated token
  out of the JSON stream.
- `extractjinja.py`: requires `llama.cpp` to be present in `../../llama.cpp`
  allows extraction of the template from a gguf file.

See also the `sse_client.c` programme that uses cURL to perform the same
function after posting the file provided as a command line argument.

...oh, I suppose you already guessed but the chat files are in the correct
format and may be passed to `/apply-template` (see `apply-template.sh`).
