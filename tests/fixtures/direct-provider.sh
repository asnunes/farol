#!/bin/sh
set -eu
if [ "${FAROL_TEST_RETURN_ARGS:-}" = 1 ]; then
    printf '{"result":"%s"}\n' "$*"
    exit
fi
case " $* " in
  *" --input-format stream-json "*)
    cat >/dev/null
    printf '%s\n' '{"type":"control_response","response":{"response":{"models":[{"value":"fixture-model","displayName":"Fixture model","supportedEffortLevels":["low","high"]}]}}}'
    ;;
  *" --model fixture-model --effort high "*)
    test "$FAROL_TEST_ACCOUNT" = private-value
    grep -q 'Why this order?'
    printf '%s\n' '{"result":"A fresh answer."}'
    ;;
  *) exit 1 ;;
esac
