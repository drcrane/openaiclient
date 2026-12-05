curl -s http://127.0.0.1:8080/apply-template \
    -H "Content-Type: application/json" \
    -d '{
        "messages": [
            {"role": "user", "content": "Assume that all relative paths are relative from the current directory. Please read the contents of test1.txt and test2.txt and tell me what is in them."}
        ],
  "tools": [
    {
      "type": "function",
      "function": {
        "name": "read",
        "description": "Read a file or directory from the local filesystem. If the path does not exist, an error is returned.",
        "parameters": {
          "type": "object",
          "properties": {
            "offset": {
              "type": "integer",
              "description": "The line number to start reading from (1-indexed)"
            },
            "add_loc": {
              "type": "boolean",
              "description": "Prefix each line with a line number for easy reference"
            },
            "path": {
              "type": "string",
              "description": "The absolute path to the file or directory to read"
            },
            "limit": {
              "type": "integer",
              "description": "The maximum number of lines to read (defaults to 2000)"
            }
          }
        }
      }
    }
    ]
    }' | jq -r '.prompt'

