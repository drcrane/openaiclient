jq -n --rawfile prompt scripts/prompt.txt \
    '{prompt: $prompt, n_predict: 512, temperature: 0.7, stream: true}' \
    | curl -N -s http://127.0.0.1:8080/completion \
        -H "Content-Type: application/json" \
        -d @-

