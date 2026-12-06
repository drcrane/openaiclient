curl -s http://127.0.0.1:9931/apply-template \
    -H "Content-Type: application/json" \
    -d "@${1}" | jq -r '.prompt'

