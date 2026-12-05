import sys

sys.path.insert(0, "../../llama.cpp/gguf-py")

from gguf import GGUFReader

model_path = sys.argv[1]

reader = GGUFReader(model_path)

field = reader.fields.get("tokenizer.chat_template")

if field is None:
    raise ValueError("No chat template found in GGUF")

template = field.contents()

with open("chat_template.jinja", "w", encoding="utf-8") as f:
    f.write(template)

print(f"Extracted {len(template)} characters")

