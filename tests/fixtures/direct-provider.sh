#!/bin/sh
set -eu
if [ "${FAROL_TEST_RETURN_ARGS:-}" = 1 ]; then
    printf '{"result":"%s"}\n' "$*"
    exit
fi
case " $* " in
  *" --input-format stream-json "*)
    cat >/dev/null
    printf '%s\n' '{"type":"control_response","response":{"response":{"models":[{"value":"fixture-model","displayName":"Fixture model","supportedEffortLevels":["low","high"],"resolvedModel":"fixture-1"},{"value":"default","displayName":"Default (recommended)","resolvedModel":"fixture-1"}]}}}'
    printf '%s\n' '{"type":"control_response","response":{"response":{"applied":{"model":"fixture-1","effort":"medium"}}}}'
    ;;
  *" --model fixture-model --effort high "*)
    test "$FAROL_TEST_ACCOUNT" = private-value
    grep -q 'Why this order?'
    printf '%s\n' '{"result":"A fresh answer."}'
    ;;
  *" --output-format json "*)
    case "$(cat)" in
      *"title and description"*) printf '%s\n' '{"result":"{\"title\":\"One draft\",\"body\":\"One send\"}"}' ;;
      *) printf '%s\n' '{"result":"One send only."}' ;;
    esac
    ;;
  *) exit 1 ;;
esac
