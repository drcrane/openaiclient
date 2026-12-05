jq -n --rawfile prompt scripts/prompt.txt \
    '{prompt: $prompt, temperature: 0.7, n_predict: 512, stream: true}' \
    | curl -N -s http://127.0.0.1:8080/completion \
        -H "Content-Type: application/json" \
        -d @- \
    | while IFS= read -r line; do
        case "$line" in
            data:\ *)
                data="${line#data: }"
                [ "$data" = "[DONE]" ] && break
                printf '%s' "$data" | jq -r '.content // empty' 
                ;;
        esac
      done
